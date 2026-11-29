//! Filesystem side-effects for clipboard records.
//!
//! `repo.rs` owns database/index transactions; `assets.rs` owns payload reads,
//! writes and thumbnail paths. This module composes best-effort removal for a
//! record, superseded payload or whole repository. Callers hold the repository
//! operation lock when cleanup is part of a mutation.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{
    assets::thumb_path_for,
    backend::{KvTree, StorageBackend},
    errors::RepositoryError,
    models::{ClipboardRecord, ContentType, RichTextMeta},
    repo::ClipboardRepository,
};

/// Publish the complete ownership marker atomically, including on a racing first open.
pub(super) fn claim_image_directory(
    directory: &Path,
    database: &Path,
) -> Result<(), RepositoryError> {
    use std::io::{ErrorKind, Write as _};
    fs::create_dir_all(directory)?;
    let directory = directory.canonicalize()?;
    let marker = directory.join(".ropy-database");
    // Keep a database and its sibling image directory relocatable together.
    let owner = directory
        .parent()
        .and_then(|parent| database.strip_prefix(parent).ok())
        .unwrap_or(database)
        .as_os_str()
        .as_encoded_bytes();
    match fs::read(&marker) {
        Ok(bytes) if bytes == owner => return Ok(()),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let mut staged = tempfile::NamedTempFile::new_in(&directory)?;
            staged.write_all(owner)?;
            staged.as_file().sync_all()?;
            match staged.persist_noclobber(&marker) {
                Ok(_) => return Ok(()),
                Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
                    if fs::read(&marker)? == owner {
                        return Ok(());
                    }
                }
                Err(error) => return Err(error.error.into()),
            }
        }
        Err(error) => return Err(error.into()),
    }
    Err(RepositoryError::DatabaseOpen(format!(
        "image directory {} belongs to another database",
        directory.display()
    )))
}

/// A sibling directory is not evidence of ownership: a copied database can
/// still refer to the original's files. Remember which database actually used
/// the conventional layout before it switched to a custom image directory.
pub(super) fn legacy_rich_text_directory(
    meta: &impl KvTree,
    database: &Path,
    images: &Path,
) -> Result<Option<PathBuf>, RepositoryError> {
    let directory = images.with_file_name("rich_text");
    let absolute = images.canonicalize()?.with_file_name("rich_text");
    let key = [
        b"rich-text-owner:".as_slice(),
        absolute.as_os_str().as_encoded_bytes(),
    ]
    .concat();
    let owner = database.as_os_str().as_encoded_bytes();
    let recorded = meta.get(&key)?;
    if images.ends_with("images") {
        if recorded.as_deref() != Some(owner) {
            meta.insert(&key, owner)?;
        }
    } else if recorded.as_deref() == Some(owner) {
        return Ok(Some(directory));
    }
    Ok(None)
}

/// Remove an image file together with its generated thumbnail.
///
/// Both removals are best-effort: missing files are ignored because callers
/// (delete / dedup) treat sidecar cleanup as advisory.
pub(super) fn remove_image_files(path: &str) {
    let _ = fs::remove_file(path);
    let thumb_path = thumb_path_for(Path::new(path));
    let _ = fs::remove_file(thumb_path);
}

impl<B: StorageBackend> ClipboardRepository<B> {
    pub(super) fn remove_owned_image(&self, path: &str) {
        if self.backend.database_path().is_none()
            || Path::new(path).parent() == Some(self.images_dir())
        {
            remove_image_files(path);
        }
    }

    /// Old records can still point into a different database's image directory.
    pub(super) fn remove_record_sidecars(&self, record: &ClipboardRecord) {
        if record.content_type == ContentType::Image {
            self.remove_owned_image(&record.content);
        }
        if let Some(meta) = record.rich_text_meta.as_ref() {
            self.remove_owned_rich_text(meta, None);
        }
    }

    pub(super) fn remove_owned_rich_text(
        &self,
        previous: &RichTextMeta,
        next: Option<&RichTextMeta>,
    ) {
        for path in [&previous.html_path, &previous.rtf_path]
            .into_iter()
            .flatten()
        {
            if self.owns_rich_text_file(path)
                && !next.is_some_and(|meta| {
                    meta.html_path.as_ref() == Some(path) || meta.rtf_path.as_ref() == Some(path)
                })
            {
                let _ = fs::remove_file(path);
            }
        }
    }
}
