#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]
//! Clipboard repository for storing and retrieving clipboard records.

use std::{
    mem::DropGuard,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use chrono::{DateTime, Local};

use super::{
    backend::{
        BackendFactory, FAVORITES_TREE, KvTree, META_TREE, RECORDS_TREE, StorageBackend,
        TIME_INDEX_LOOKUP_TREE, TIME_INDEX_TREE, TreeKey, TreeWrite,
        redb::{RedbBackend, redb_backend_factory},
    },
    errors::RepositoryError,
    models::{ClipboardRecord, ContentType, RichTextMeta},
    sidecar::remove_image_files,
    time_index::TimeIndex,
};
use crate::repository::{
    assets::{
        PendingImage, image_path_for_hash, remove_rich_text_files, save_rich_text_files_to_dir,
    },
    content_hash, normalize_file_paths,
};

fn image_directory_key(directory: &Path) -> Vec<u8> {
    [
        b"owned-images:".as_slice(),
        directory.as_os_str().as_encoded_bytes(),
    ]
    .concat()
}

/// Only known older versions may use the historical reset migration.
const SCHEMA_VERSION: u64 = 3;

/// Thread-safe clipboard history with atomic index mutations and owned payload paths.
#[derive(Debug)]
pub struct ClipboardRepository<B: StorageBackend = RedbBackend> {
    // Protect complete repository read/modify/write operations, including sidecar cleanup.
    operation_lock: Mutex<()>,
    pub(super) backend: B,
    pub(super) records: B::Tree,
    pub(super) time_index: TimeIndex<B::Tree>,
    pub(super) favorites: B::Tree,
    images_dir: PathBuf,
    rich_text_dir: PathBuf,
    owned_legacy_rich_text_dir: Option<PathBuf>,
}

impl ClipboardRepository<RedbBackend> {
    /// Open history in the current user's default application data directory.
    ///
    /// # Errors
    /// Returns an error if the data directory is unavailable or storage initialization fails.
    pub fn new() -> Result<Self, RepositoryError> {
        let db_path = Self::default_db_path()?;
        let images_dir = dirs::data_local_dir()
            .ok_or(RepositoryError::DataDirNotFound)?
            .join("ropy")
            .join("images");
        Self::init(&db_path, images_dir, redb_backend_factory)
    }

    /// Open a repository at application-selected database and image paths.
    ///
    /// # Errors
    /// Returns an error if storage cannot be opened, migrated or repaired.
    pub fn open(db_path: &Path, images_dir: PathBuf) -> Result<Self, RepositoryError> {
        Self::init(&db_path.to_path_buf(), images_dir, redb_backend_factory)
    }

    fn default_db_path() -> Result<PathBuf, RepositoryError> {
        Ok(dirs::data_local_dir()
            .ok_or(RepositoryError::DataDirNotFound)?
            .join("ropy")
            .join("clipboard.redb"))
    }
}

impl<B: StorageBackend> ClipboardRepository<B> {
    /// Build a repository against an explicitly chosen backend. Tests use
    /// this seam to inject the in-memory backend; production goes through
    /// [`ClipboardRepository::new`].
    ///
    /// # Errors
    /// Returns an error if backend creation, schema initialization or index repair fails.
    pub fn init(
        db_path: &PathBuf,
        images_dir: PathBuf,
        factory: BackendFactory<B>,
    ) -> Result<Self, RepositoryError> {
        Self::from_backend(factory(db_path)?, images_dir)
    }

    /// Initialize history metadata and repair indexes using the supplied backend.
    /// The conventional `images` directory keeps its sibling `rich_text`.
    /// A custom image directory stores new rich-text sidecars inside itself.
    ///
    /// # Errors
    /// Returns an error if schema initialization or index repair fails.
    pub fn from_backend(backend: B, images_dir: PathBuf) -> Result<Self, RepositoryError> {
        let meta = backend.open_tree(META_TREE)?;
        let records = backend.open_tree(RECORDS_TREE)?;
        let time_index = TimeIndex::new(
            backend.open_tree(TIME_INDEX_TREE)?,
            backend.open_tree(TIME_INDEX_LOOKUP_TREE)?,
        );
        let favorites = backend.open_tree(FAVORITES_TREE)?;

        let rich_text_dir = if images_dir.ends_with("images") {
            images_dir.with_file_name("rich_text")
        } else {
            images_dir.join("rich_text")
        };
        let mut repository = Self {
            operation_lock: Mutex::new(()),
            backend,
            records,
            time_index,
            favorites,
            images_dir,
            rich_text_dir,
            owned_legacy_rich_text_dir: None,
        };
        let stored_version = repository.schema_version(&meta)?;
        if let Some(path) = repository.backend.database_path() {
            super::sidecar::claim_image_directory(&repository.images_dir, path)?;
        }
        if stored_version != Some(SCHEMA_VERSION) {
            if stored_version.is_some() {
                repository.clear()?;
            }
            meta.insert(b"schema_version", &SCHEMA_VERSION.to_be_bytes())?;
            repository.flush()?;
        }
        if let Some(database) = repository.backend.database_path() {
            let directory_key = image_directory_key(&repository.images_dir);
            if meta.get(&directory_key)?.is_none() {
                meta.insert(&directory_key, b"")?;
            }
            repository.owned_legacy_rich_text_dir = super::sidecar::legacy_rich_text_directory(
                &meta,
                database,
                &repository.images_dir,
            )?;
        }
        repository.repair_time_index()?;
        Ok(repository)
    }

    pub(super) fn owns_rich_text_file(&self, file: &str) -> bool {
        Path::new(file).parent().is_some_and(|parent| {
            parent == self.rich_text_dir
                || Some(parent) == self.owned_legacy_rich_text_dir.as_deref()
        })
    }

    /// Return the directory where captures must persist image payloads.
    pub fn images_dir(&self) -> &Path {
        &self.images_dir
    }

    /// Flush pending backend changes.
    ///
    /// # Errors
    /// Returns an error if the backend cannot flush pending writes.
    pub fn flush(&self) -> Result<(), RepositoryError> {
        self.backend.flush()
    }

    fn repair_time_index(&self) -> Result<(), RepositoryError> {
        self.time_index.repair(&self.records, &self.backend)
    }

    fn schema_version(&self, meta: &impl KvTree) -> Result<Option<u64>, RepositoryError> {
        match meta.get(b"schema_version")? {
            Some(v) if v.len() == 8 => {
                let stored =
                    u64::from_be_bytes(v[..8].try_into().map_err(|_| {
                        RepositoryError::Deserialization("bad schema version".into())
                    })?);
                match stored {
                    SCHEMA_VERSION | 2 => Ok(Some(stored)),
                    _ => Err(RepositoryError::DatabaseOpen(format!(
                        "unsupported schema version {stored}"
                    ))),
                }
            }
            None if self.records.is_empty()?
                && self.favorites.is_empty()?
                && meta.is_empty()?
                && self.backend.open_tree(TIME_INDEX_TREE)?.is_empty()?
                && self.backend.open_tree(TIME_INDEX_LOOKUP_TREE)?.is_empty()? =>
            {
                Ok(None)
            }
            _ => Err(RepositoryError::DatabaseOpen(
                "missing or malformed schema version".into(),
            )),
        }
    }
}

impl<B: StorageBackend> Drop for ClipboardRepository<B> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

impl<B: StorageBackend> ClipboardRepository<B> {
    /// Commit an encoded image capture and its record under the operation lock.
    ///
    /// New payloads are removed on failure; an existing record's files survive.
    /// Preparation owns private files, so abandoned or concurrent captures cannot
    /// delete or replace another capture's hash-named payload outside this lock.
    ///
    /// # Errors
    /// Returns an error if payload installation or the record transaction fails.
    pub fn save_pending_image(
        &self,
        image: PendingImage,
    ) -> Result<ClipboardRecord, RepositoryError> {
        self.save_pending_image_at(image, Local::now())
    }

    /// Commit an encoded image using its capture time, not encoding completion time.
    ///
    /// # Errors
    /// Returns an error if payload installation or the record transaction fails.
    pub fn save_pending_image_at(
        &self,
        image: PendingImage,
        captured_at: DateTime<Local>,
    ) -> Result<ClipboardRecord, RepositoryError> {
        let _operation = self.lock_operation();
        let id = image.hash();
        let key = id.to_be_bytes();
        let existing = self
            .get_raw(&key)?
            .map(|bytes| {
                postcard::from_bytes::<ClipboardRecord>(&bytes)
                    .map_err(|error| RepositoryError::Deserialization(error.to_string()))
            })
            .transpose()?;
        let destination = image_path_for_hash(&self.images_dir, id);
        let path = destination.to_string_lossy().into_owned();
        let is_new = existing.is_none();
        let mut record = existing.unwrap_or_else(|| {
            ClipboardRecord::new(id, path.clone(), captured_at, ContentType::Image)
        });
        record.created_at = record.created_at.max(captured_at);
        let stored = Path::new(&record.content);
        // A relocated profile already contains the canonical payload. Do not
        // adopt arbitrary external files or overwrite a still-resolvable path.
        if record.content_type == ContentType::Image
            && stored != destination
            && stored.file_name() == destination.file_name()
            && stored.try_exists().is_ok_and(|exists| !exists)
            && destination.is_file()
            && let Some(old_directory) = stored.parent()
            && self
                .backend
                .open_tree(META_TREE)?
                .get(&image_directory_key(old_directory))?
                .is_some()
        {
            record.content.clone_from(&path);
        }
        // Repair the canonical cache for an existing image as well. Other record
        // paths remain authoritative (including repositories opened by consumers).
        if (is_new || (record.content_type == ContentType::Image && record.content == path))
            && let Err(error) = image.install(&destination)
        {
            if is_new {
                remove_image_files(&path);
            }
            return Err(error.into());
        }
        if let Err(error) = self.put_indexed_record(&key, &record) {
            if is_new {
                remove_image_files(&path);
            }
            return Err(error);
        }
        drop(image);
        Ok(record)
    }

    /// Insert or refresh a record keyed by its content hash. A duplicate
    /// hash bumps `created_at` only — the existing payload is preserved so
    /// re-copies surface at the top of the board without churning storage.
    ///
    /// # Errors
    /// Returns an error if record decoding, encoding or the index transaction fails.
    pub fn save(
        &self,
        content: String,
        content_type: ContentType,
    ) -> Result<ClipboardRecord, RepositoryError> {
        self.save_at(content, content_type, Local::now())
    }

    /// Insert or refresh content at its capture time. Late captures cannot move time backward.
    ///
    /// # Errors
    /// Returns an error if record decoding, encoding or the index transaction fails.
    pub fn save_at(
        &self,
        content: String,
        content_type: ContentType,
        captured_at: DateTime<Local>,
    ) -> Result<ClipboardRecord, RepositoryError> {
        let _operation = self.lock_operation();
        let id = content_hash(&content, &content_type);
        let key = id.to_be_bytes();

        if let Some(existing) = self.get_raw(&key)? {
            let mut record: ClipboardRecord = postcard::from_bytes(&existing)
                .map_err(|e| RepositoryError::Deserialization(e.to_string()))?;
            record.created_at = record.created_at.max(captured_at);
            self.put_indexed_record(&key, &record)?;
            return Ok(record);
        }

        let record = ClipboardRecord {
            id,
            content,
            created_at: captured_at,
            content_type,
            pinned: false,
            rich_text_meta: None,
        };
        self.put_indexed_record(&key, &record)?;
        Ok(record)
    }

    /// Persist an image record whose payload already lives at `file_path`.
    /// On a duplicate hash the new file is deleted to avoid leaking sidecar
    /// blobs, and only `created_at` is bumped on the existing record.
    ///
    /// # Errors
    /// Returns an error if record decoding or the index transaction fails.
    pub fn save_image_from_path(
        &self,
        file_path: String,
        image_content_hash: u64,
    ) -> Result<ClipboardRecord, RepositoryError> {
        self.save_image_from_path_with_clock(file_path, image_content_hash, Local::now)
    }

    pub(super) fn save_image_from_path_with_clock(
        &self,
        file_path: String,
        image_content_hash: u64,
        capture_time: impl FnOnce() -> DateTime<Local>,
    ) -> Result<ClipboardRecord, RepositoryError> {
        let _operation = self.lock_operation();
        let id = image_content_hash;
        let key = id.to_be_bytes();
        let captured_at = capture_time();

        if let Some(existing) = self.get_raw(&key)? {
            let mut record: ClipboardRecord = postcard::from_bytes(&existing)
                .map_err(|e| RepositoryError::Deserialization(e.to_string()))?;
            record.created_at = record.created_at.max(captured_at);
            self.put_indexed_record(&key, &record)?;
            if record.content != file_path {
                self.remove_owned_image(&file_path);
            }
            return Ok(record);
        }

        let record = ClipboardRecord {
            id,
            content: file_path,
            created_at: captured_at,
            content_type: ContentType::Image,
            pinned: false,
            rich_text_meta: None,
        };
        self.put_indexed_record(&key, &record)?;
        Ok(record)
    }

    /// Insert or refresh a plain-text record.
    ///
    /// # Errors
    /// Returns an error if record encoding, decoding or the index transaction fails.
    pub fn save_text(&self, content: String) -> Result<ClipboardRecord, RepositoryError> {
        self.save(content, ContentType::Text)
    }

    /// Normalize and persist a file list. Errors when the list is empty so
    /// callers don't accidentally insert a record with no payload.
    ///
    /// # Errors
    /// Returns an error for an empty file list, serialization failure or failed index transaction.
    pub fn save_files(&self, paths: &[String]) -> Result<ClipboardRecord, RepositoryError> {
        self.save_files_at(paths, Local::now())
    }

    /// Normalize and persist a file list using its capture time.
    ///
    /// # Errors
    /// Returns an error for an empty list, serialization failure or failed index transaction.
    pub fn save_files_at(
        &self,
        paths: &[String],
        captured_at: DateTime<Local>,
    ) -> Result<ClipboardRecord, RepositoryError> {
        let normalized = normalize_file_paths(paths);
        if normalized.is_empty() {
            return Err(RepositoryError::Query("file list is empty".to_string()));
        }

        let content = serde_json::to_string(&normalized)
            .map_err(|error| RepositoryError::Serialization(error.to_string()))?;

        self.save_at(content, ContentType::FilePath, captured_at)
    }

    /// Persist rich-text representations and atomically replace their record metadata.
    ///
    /// # Errors
    /// Returns an error if payload staging or the record/index transaction fails.
    pub fn save_rich_text(
        &self,
        plain_text: String,
        html: Option<&str>,
        rtf: Option<&str>,
    ) -> Result<ClipboardRecord, RepositoryError> {
        self.save_rich_text_at(plain_text, html, rtf, Local::now())
    }

    /// Persist rich text at capture time, preserving a newer same-content capture.
    ///
    /// # Errors
    /// Returns an error if payload staging or the record/index transaction fails.
    pub fn save_rich_text_at(
        &self,
        plain_text: String,
        html: Option<&str>,
        rtf: Option<&str>,
        captured_at: DateTime<Local>,
    ) -> Result<ClipboardRecord, RepositoryError> {
        let _operation = self.lock_operation();
        let id = content_hash(&plain_text, &ContentType::RichText);
        let key = id.to_be_bytes();
        let existing = self.get_raw(&key)?;
        let existing: Option<ClipboardRecord> = existing
            .map(|bytes| {
                postcard::from_bytes(&bytes)
                    .map_err(|error| RepositoryError::Deserialization(error.to_string()))
            })
            .transpose()?;
        if let Some(record) = &existing
            && record.created_at > captured_at
        {
            return Ok(record.clone());
        }
        // Staged sidecars belong to no record until the write below commits, so
        // every early return from here on removes them. `dismiss` disarms the guard.
        let staged = DropGuard::new(
            save_rich_text_files_to_dir(id, html, rtf, &self.rich_text_dir)?,
            remove_staged_rich_text,
        );

        if let Some(mut record) = existing {
            record.created_at = captured_at;
            let previous_meta = record.rich_text_meta.clone();
            if let Some(meta) = staged.as_ref() {
                record.rich_text_meta = Some(meta.clone());
            }
            self.put_indexed_record(&key, &record)?;
            let _ = DropGuard::dismiss(staged);
            if let (Some(previous), Some(next)) =
                (previous_meta.as_ref(), record.rich_text_meta.as_ref())
            {
                self.remove_owned_rich_text(previous, Some(next));
            }
            return Ok(record);
        }

        let record = ClipboardRecord {
            id,
            content: plain_text,
            created_at: captured_at,
            content_type: ContentType::RichText,
            pinned: false,
            rich_text_meta: (*staged).clone(),
        };
        self.put_indexed_record(&key, &record)?;
        let _ = DropGuard::dismiss(staged);
        Ok(record)
    }
}

/// Remove sidecars staged for a record write that never committed.
fn remove_staged_rich_text(meta: Option<RichTextMeta>) {
    if let Some(meta) = meta {
        remove_rich_text_files(&meta);
    }
}

impl<B: StorageBackend> ClipboardRepository<B> {
    /// Load a record by its stable content identity.
    ///
    /// # Errors
    /// Returns an error if the record cannot be read or decoded.
    pub fn get_by_id(&self, id: u64) -> Result<Option<ClipboardRecord>, RepositoryError> {
        let key = id.to_be_bytes();
        match self.get_raw(&key)? {
            Some(value) => {
                let record = postcard::from_bytes(&value)
                    .map_err(|e| RepositoryError::Deserialization(e.to_string()))?;
                Ok(Some(record))
            }
            None => Ok(None),
        }
    }

    /// Return the number of stored records.
    ///
    /// # Errors
    /// Returns an error if the backend cannot read the record count.
    pub fn count(&self) -> Result<usize, RepositoryError> {
        self.records.len()
    }
}

impl<B: StorageBackend> ClipboardRepository<B> {
    /// Toggle an existing record's pinned state.
    ///
    /// # Errors
    /// Returns an error if the record does not exist or cannot be read, encoded,
    /// or transactionally updated.
    pub fn toggle_pin(&self, id: u64) -> Result<(), RepositoryError> {
        let _operation = self.lock_operation();
        let mut record = self
            .get_by_id(id)?
            .ok_or_else(|| RepositoryError::Query("record not found".to_string()))?;

        record.pinned.toggle();

        let key = id.to_be_bytes();
        self.put_indexed_record(&key, &record)?;
        Ok(())
    }

    /// Delete a record and its payload files, returning whether it existed.
    ///
    /// An unreadable record is removed together with its index entries: the
    /// board cannot display it, so refusing the deletion would leave a slot the
    /// user can never clear.
    ///
    /// # Errors
    /// Returns an error if the deletion transaction cannot be committed.
    pub fn delete(&self, id: u64) -> Result<bool, RepositoryError> {
        let _operation = self.lock_operation();
        let record = self.load_record(id)?;
        let key = id.to_be_bytes();
        let time_keys = self.time_index.deletion_keys(id, record.as_ref())?;
        let mut removals = vec![
            TreeKey::new(RECORDS_TREE, &key),
            TreeKey::new(FAVORITES_TREE, &key),
            TreeKey::new(TIME_INDEX_LOOKUP_TREE, &key),
        ];
        for time_key in &time_keys {
            removals.push(TreeKey::new(TIME_INDEX_TREE, time_key));
        }
        let removed = self
            .backend
            .remove_batch(&removals)?
            .first()
            .copied()
            .unwrap_or(false);

        if removed && let Some(record) = record.as_ref() {
            self.remove_record_sidecars(record);
        }
        Ok(removed)
    }

    /// Wipe every record and its on-disk sidecars (images + rich text).
    ///
    /// # Errors
    /// Returns an error if the backend cannot commit the clear operation.
    pub fn clear(&self) -> Result<(), RepositoryError> {
        let _operation = self.lock_operation();
        // Older databases can share the same rich-text directory. Only the
        // paths in committed records identify which payloads belong to us.
        let mut images = Vec::new();
        let mut rich_text_paths = Vec::new();

        self.records.scan_ascending(&mut |_, bytes| {
            if let Ok(record) = postcard::from_bytes::<ClipboardRecord>(bytes) {
                if record.content_type == ContentType::Image
                    && Path::new(&record.content).parent() == Some(&self.images_dir)
                {
                    images.push(record.content);
                }
                if let Some(meta) = record.rich_text_meta {
                    for file in [meta.html_path, meta.rtf_path].into_iter().flatten() {
                        if self.owns_rich_text_file(&file) {
                            rich_text_paths.push(file);
                        }
                    }
                }
            }
            true
        })?;
        self.backend.clear_batch(&[
            RECORDS_TREE,
            TIME_INDEX_TREE,
            TIME_INDEX_LOOKUP_TREE,
            FAVORITES_TREE,
        ])?;
        for path in images {
            remove_image_files(&path);
        }
        for path in rich_text_paths {
            if let Err(error) = std::fs::remove_file(&path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!(%error, %path, "failed to remove rich-text sidecar");
            }
        }
        Ok(())
    }
}

impl<B: StorageBackend> ClipboardRepository<B> {
    pub(super) fn lock_operation(&self) -> MutexGuard<'_, ()> {
        self.operation_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn get_raw(&self, key: &[u8]) -> Result<Option<Vec<u8>>, RepositoryError> {
        self.records.get(key)
    }

    /// Called while the operation lock protects the preceding record read.
    /// The backend commits the record and both indexes in one durable transaction.
    fn put_indexed_record(
        &self,
        key: &[u8],
        record: &ClipboardRecord,
    ) -> Result<(), RepositoryError> {
        let value = postcard::to_allocvec(record)
            .map_err(|e| RepositoryError::Serialization(e.to_string()))?;
        let timestamp = record.created_at.timestamp_millis();
        let time_key = TimeIndex::<B::Tree>::encode_key(timestamp, record.id);
        let index_value = [u8::from(record.pinned), record.content_type.as_tag()];
        let old_time_key = self.time_index.key_for_id(record.id)?;
        let timestamp_bytes = timestamp.to_be_bytes();
        let mut writes = Vec::with_capacity(4);
        if let Some(old_key) = old_time_key.as_ref() {
            writes.push(TreeWrite::Remove(TreeKey::new(TIME_INDEX_TREE, old_key)));
        }
        writes.extend([
            TreeWrite::Insert(TreeKey::new(RECORDS_TREE, key), &value),
            TreeWrite::Insert(TreeKey::new(TIME_INDEX_TREE, &time_key), &index_value),
            TreeWrite::Insert(TreeKey::new(TIME_INDEX_LOOKUP_TREE, key), &timestamp_bytes),
        ]);
        self.backend.write_batch(&writes)
    }

    /// Load a record by id, skipping (with a warn log) a failed deserialization
    /// so a single corrupt entry can't break list rendering.
    /// Storage read failures invalidate the snapshot instead of hiding records.
    pub(super) fn load_record(&self, id: u64) -> Result<Option<ClipboardRecord>, RepositoryError> {
        let Some(value) = self.get_raw(&id.to_be_bytes())? else {
            return Ok(None);
        };
        match postcard::from_bytes(&value) {
            Ok(record) => Ok(Some(record)),
            Err(error) => {
                tracing::warn!(%error, id, "skipping record that failed to deserialize");
                Ok(None)
            }
        }
    }

    pub(super) fn decode_u64_key(bytes: &[u8]) -> Option<u64> {
        let key: [u8; 8] = bytes.try_into().ok()?;
        Some(u64::from_be_bytes(key))
    }
}
