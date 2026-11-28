//! redb-based implementation of the [`StorageBackend`] trait.
//!
//! All `redb` crate dependencies are confined to this module so that
//! swapping the database only requires providing an alternative
//! [`StorageBackend`] implementation.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use redb::{Database, ReadableDatabase, ReadableTable, ReadableTableMetadata, TableDefinition};

use crate::repository::{
    backend::{KvTree, StorageBackend, TreeKey, TreeWrite},
    errors::RepositoryError,
};

/// Maximum page cache size for the redb database (8 MB).
const DB_CACHE_CAPACITY: usize = 8 * 1024 * 1024;

type RedbTableDefinition<'a> = TableDefinition<'a, &'static [u8], &'static [u8]>;

/// A [`StorageBackend`] backed by the redb embedded database.
#[derive(Debug)]
pub struct RedbBackend {
    db: Arc<Database>,
    path: PathBuf,
    #[cfg(test)]
    fail_write_after: std::sync::atomic::AtomicUsize,
}

impl RedbBackend {
    /// Open a redb database at the given path with tuned defaults.
    ///
    /// # Errors
    /// Returns an error if the database cannot be opened or its parent directory created.
    pub fn open(db_path: &PathBuf) -> Result<Self, RepositoryError> {
        let mut directory = fs::DirBuilder::new();
        let mut options = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
            directory.mode(0o700);
            options.mode(0o600);
        }
        if let Some(parent) = db_path.parent() {
            directory
                .recursive(true)
                .create(parent)
                .map_err(|error| RepositoryError::DatabaseOpen(error.to_string()))?;
        }
        let file = options
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(db_path)
            .map_err(|error| RepositoryError::DatabaseOpen(error.to_string()))?;
        let mut builder = redb::Builder::new();
        builder.set_cache_size(DB_CACHE_CAPACITY);
        let db = builder
            .create_with_backend(redb::backends::FileBackend::new(file))
            .map_err(|error| RepositoryError::DatabaseOpen(error.to_string()))?;

        Ok(Self {
            db: Arc::new(db),
            path: db_path.canonicalize()?,
            #[cfg(test)]
            fail_write_after: std::sync::atomic::AtomicUsize::new(usize::MAX),
        })
    }

    #[cfg(test)]
    pub(crate) fn fail_write_after(&self, writes: usize) {
        self.fail_write_after
            .store(writes, std::sync::atomic::Ordering::SeqCst);
    }
}

impl StorageBackend for RedbBackend {
    type Tree = RedbTree;

    fn database_path(&self) -> Option<&std::path::Path> {
        Some(&self.path)
    }

    fn open_tree(&self, name: &str) -> Result<Self::Tree, RepositoryError> {
        RedbTree::open(self.db.clone(), name.to_string())
    }

    fn write_batch(&self, writes: &[TreeWrite<'_>]) -> Result<(), RepositoryError> {
        let transaction = self
            .db
            .begin_write()
            .map_err(|error| RepositoryError::Insert(error.to_string()))?;
        #[cfg(test)]
        let fail_after = self
            .fail_write_after
            .swap(usize::MAX, std::sync::atomic::Ordering::SeqCst);
        for (index, write) in writes.iter().enumerate() {
            #[cfg(not(test))]
            let _ = index;
            #[cfg(test)]
            if index == fail_after {
                return Err(RepositoryError::Insert(
                    "injected transaction failure".into(),
                ));
            }
            match write {
                TreeWrite::Insert(key, value) => {
                    let mut table = transaction
                        .open_table(RedbTree::table_definition(key.tree))
                        .map_err(|error| RepositoryError::Insert(error.to_string()))?;
                    table
                        .insert(key.key, *value)
                        .map_err(|error| RepositoryError::Insert(error.to_string()))?;
                }
                TreeWrite::Remove(key) => {
                    let mut table = transaction
                        .open_table(RedbTree::table_definition(key.tree))
                        .map_err(|error| RepositoryError::Delete(error.to_string()))?;
                    table
                        .remove(key.key)
                        .map_err(|error| RepositoryError::Delete(error.to_string()))?;
                }
            }
        }
        #[cfg(test)]
        if writes.len() == fail_after {
            return Err(RepositoryError::Insert("injected commit failure".into()));
        }
        transaction
            .commit()
            .map_err(|error| RepositoryError::Insert(error.to_string()))
    }

    fn remove_batch(&self, removals: &[TreeKey<'_>]) -> Result<Vec<bool>, RepositoryError> {
        let write_txn = self
            .db
            .begin_write()
            .map_err(|error| RepositoryError::Delete(error.to_string()))?;
        let mut results = Vec::with_capacity(removals.len());
        for removal in removals {
            let removed = {
                let mut table = write_txn
                    .open_table(RedbTree::table_definition(removal.tree))
                    .map_err(|error| RepositoryError::Delete(error.to_string()))?;
                table
                    .remove(removal.key)
                    .map_err(|error| RepositoryError::Delete(error.to_string()))?
                    .is_some()
            };
            results.push(removed);
        }
        write_txn
            .commit()
            .map_err(|error| RepositoryError::Delete(error.to_string()))?;
        Ok(results)
    }

    fn clear_batch(&self, trees: &[&'static str]) -> Result<(), RepositoryError> {
        let write_txn = self
            .db
            .begin_write()
            .map_err(|error| RepositoryError::Delete(error.to_string()))?;
        for tree_name in trees {
            let mut table = write_txn
                .open_table(RedbTree::table_definition(tree_name))
                .map_err(|error| RepositoryError::Delete(error.to_string()))?;
            table
                .retain(|_, _| false)
                .map_err(|error| RepositoryError::Delete(error.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|error| RepositoryError::Delete(error.to_string()))
    }

    fn flush(&self) -> Result<(), RepositoryError> {
        // redb writes are durably committed per transaction by default.
        Ok(())
    }
}

/// Factory function that creates a [`RedbBackend`].
///
/// # Errors
/// Returns an error if the database cannot be opened or its parent directory created.
pub fn redb_backend_factory(db_path: &PathBuf) -> Result<RedbBackend, RepositoryError> {
    RedbBackend::open(db_path)
}

/// A named table backed by shared redb transactions.
#[derive(Debug)]
pub struct RedbTree {
    db: Arc<Database>,
    name: String,
    write_lock: Mutex<()>,
    #[cfg(test)]
    fail_next_len: std::sync::atomic::AtomicBool,
}

impl RedbTree {
    fn open(db: Arc<Database>, name: String) -> Result<Self, RepositoryError> {
        let write_txn = db
            .begin_write()
            .map_err(|error| RepositoryError::TreeOpen(error.to_string()))?;
        {
            let table = write_txn
                .open_table(Self::table_definition(&name))
                .map_err(|error| RepositoryError::TreeOpen(error.to_string()))?;
            table
                .len()
                .map_err(|error| RepositoryError::TreeOpen(error.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|error| RepositoryError::TreeOpen(error.to_string()))?;

        Ok(Self {
            db,
            name,
            write_lock: Mutex::new(()),
            #[cfg(test)]
            fail_next_len: std::sync::atomic::AtomicBool::new(false),
        })
    }

    #[cfg(test)]
    pub(crate) fn fail_next_len(&self) {
        self.fail_next_len
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    const fn table_definition(name: &str) -> RedbTableDefinition<'_> {
        TableDefinition::new(name)
    }

    fn with_read_table<R>(
        &self,
        operation: impl FnOnce(
            &redb::ReadOnlyTable<&'static [u8], &'static [u8]>,
        ) -> Result<R, RepositoryError>,
    ) -> Result<R, RepositoryError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|error| RepositoryError::Query(error.to_string()))?;
        let table = read_txn
            .open_table(Self::table_definition(&self.name))
            .map_err(|error| RepositoryError::Query(error.to_string()))?;
        operation(&table)
    }

    fn with_write_table<R>(
        &self,
        error_mapper: fn(String) -> RepositoryError,
        operation: impl FnOnce(
            &mut redb::Table<'_, &'static [u8], &'static [u8]>,
        ) -> Result<R, RepositoryError>,
    ) -> Result<R, RepositoryError> {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let write_txn = self
            .db
            .begin_write()
            .map_err(|error| error_mapper(error.to_string()))?;
        let result = {
            let mut table = write_txn
                .open_table(Self::table_definition(&self.name))
                .map_err(|error| error_mapper(error.to_string()))?;
            operation(&mut table)?
        };
        write_txn
            .commit()
            .map_err(|error| error_mapper(error.to_string()))?;
        Ok(result)
    }
}

impl KvTree for RedbTree {
    fn insert(&self, key: &[u8], value: &[u8]) -> Result<(), RepositoryError> {
        self.with_write_table(RepositoryError::Insert, |table| {
            let replaced = table
                .insert(key, value)
                .map_err(|error| RepositoryError::Insert(error.to_string()))?;
            Ok(replaced.is_some())
        })?;
        Ok(())
    }

    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, RepositoryError> {
        self.with_read_table(|table| {
            let value = table
                .get(key)
                .map_err(|error| RepositoryError::Query(error.to_string()))?;
            Ok(value.map(|guard| guard.value().to_vec()))
        })
    }

    fn remove(&self, key: &[u8]) -> Result<bool, RepositoryError> {
        let removed = self.with_write_table(RepositoryError::Delete, |table| {
            let removed = table
                .remove(key)
                .map_err(|error| RepositoryError::Delete(error.to_string()))?;
            Ok(removed.is_some())
        })?;

        Ok(removed)
    }

    fn len(&self) -> Result<usize, RepositoryError> {
        self.with_read_table(|table| {
            #[cfg(test)]
            if self
                .fail_next_len
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return Err(RepositoryError::Query("injected count read failure".into()));
            }
            table
                .len()
                .map(|len| usize::try_from(len).unwrap_or(usize::MAX))
                .map_err(|error| RepositoryError::Query(error.to_string()))
        })
    }

    #[cfg(test)]
    fn clear(&self) -> Result<(), RepositoryError> {
        self.with_write_table(RepositoryError::Delete, |table| {
            table
                .retain(|_, _| false)
                .map_err(|error| RepositoryError::Delete(error.to_string()))?;
            Ok(())
        })?;
        Ok(())
    }

    fn scan_ascending(
        &self,
        callback: &mut dyn FnMut(&[u8], &[u8]) -> bool,
    ) -> Result<(), RepositoryError> {
        self.with_read_table(|table| {
            let iter = table
                .iter()
                .map_err(|error| RepositoryError::Query(error.to_string()))?;

            for entry in iter {
                let (key, value) =
                    entry.map_err(|error| RepositoryError::Query(error.to_string()))?;
                if !callback(key.value(), value.value()) {
                    break;
                }
            }
            Ok(())
        })
    }

    fn scan_descending(
        &self,
        callback: &mut dyn FnMut(&[u8], &[u8]) -> bool,
    ) -> Result<(), RepositoryError> {
        self.with_read_table(|table| {
            let iter = table
                .iter()
                .map_err(|error| RepositoryError::Query(error.to_string()))?;

            for entry in iter.rev() {
                let (key, value) =
                    entry.map_err(|error| RepositoryError::Query(error.to_string()))?;
                if !callback(key.value(), value.value()) {
                    break;
                }
            }
            Ok(())
        })
    }
}
