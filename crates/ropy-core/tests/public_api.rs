//! Verify persistence and recovery through the API available to desktop consumers.

use ropy_core::{
    config::{Language, Settings, ThemeId},
    repository::{ClipboardRepository, assets::load_rich_text_html},
};

#[test]
fn test_repository_reopen_preserves_rich_text_pin_and_favorite()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let database = directory.path().join("history.redb");
    let images = directory.path().join("images");
    let id = {
        let repository = ClipboardRepository::open(&database, images.clone())?;
        let record = repository.save_rich_text("hello".into(), Some("<b>hello</b>"), None)?;
        repository.toggle_pin(record.id)?;
        repository.toggle_favorite(record.id)?;
        repository.flush()?;
        record.id
    };

    let repository = ClipboardRepository::open(&database, images)?;
    let records = repository.get_display_records(1)?;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].id, id);
    assert!(records[0].pinned);
    assert_eq!(repository.favorite_ids()?, vec![id]);
    assert_eq!(
        records[0]
            .rich_text_meta
            .as_ref()
            .and_then(load_rich_text_html)
            .as_deref(),
        Some("<b>hello</b>")
    );
    Ok(())
}

#[test]
fn test_image_payloads_remain_owned_after_database_reopen() -> Result<(), Box<dyn std::error::Error>>
{
    use ropy_core::repository::assets::{PendingImage, thumb_path_for};
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let images = root.join("images");
    let a = root.join("a.redb");
    let b = root.join("b.redb");
    let pixels = image::DynamicImage::new_rgba8(2, 3);
    let first = ClipboardRepository::open(&a, images.clone())?;
    let record = first.save_pending_image(PendingImage::encode(&pixels, 42, &images)?)?;
    let path = std::path::Path::new(&record.content);
    let thumb = thumb_path_for(path);
    drop(first);
    assert!(ClipboardRepository::open(&b, images.clone()).is_err());
    let second = ClipboardRepository::open(&b, root.join("other-images"))?;
    let neighbor =
        second.save_pending_image(PendingImage::encode(&pixels, 42, second.images_dir())?)?;
    second.clear()?;
    assert!(!std::path::Path::new(&neighbor.content).exists());
    assert_eq!(image::open(path)?.to_rgba8(), pixels.to_rgba8());
    assert!(thumb.is_file());
    let first = ClipboardRepository::open(&a, images)?;
    assert!(first.delete(record.id)?);
    assert!(!path.exists());
    assert!(!thumb.exists());
    Ok(())
}

#[test]
fn test_copied_database_edits_preserve_original_rich_text() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let database = root.join("original.redb");
    let copy = root.join("copy.redb");
    let images = root.join("images");
    let repo = ClipboardRepository::open(&database, images.clone())?;
    let deleted = repo.save_rich_text("one".into(), Some("<b>one</b>"), None)?;
    let replaced = repo.save_rich_text("two".into(), Some("<b>two</b>"), None)?;
    drop(repo);
    std::fs::copy(&database, &copy)?;

    let replica = ClipboardRepository::open(&copy, root.join("copy-images"))?;
    assert!(replica.delete(deleted.id)?);
    replica.save_rich_text("two".into(), Some("<i>new</i>"), None)?;
    let original = ClipboardRepository::open(&database, images)?;
    for (id, html) in [(deleted.id, "<b>one</b>"), (replaced.id, "<b>two</b>")] {
        let record = original.get_by_id(id)?.ok_or("missing original")?;
        assert_eq!(
            record
                .rich_text_meta
                .as_ref()
                .and_then(load_rich_text_html)
                .as_deref(),
            Some(html)
        );
    }
    Ok(())
}

#[test]
fn test_image_recapture_repairs_relocated_profile_path() -> Result<(), Box<dyn std::error::Error>> {
    use ropy_core::repository::assets::PendingImage;
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("old");
    let new = dir.path().join("new");
    let pixels = image::DynamicImage::new_rgba8(2, 3);
    let repo = ClipboardRepository::open(&old.join("history.redb"), old.join("images"))?;
    let first = repo.save_pending_image(PendingImage::encode(&pixels, 42, repo.images_dir())?)?;
    repo.toggle_pin(first.id)?;
    let external = dir.path().join("external/images/43.png");
    repo.save_image_from_path(external.to_str().ok_or("non-UTF-8 fixture")?.into(), 43)?;
    std::fs::copy(&first.content, repo.images_dir().join("43.png"))?;
    drop(repo);
    std::fs::rename(old, &new)?;
    let repo = ClipboardRepository::open(&new.join("history.redb"), new.join("images"))?;
    let record = repo.save_pending_image(PendingImage::encode(&pixels, 42, repo.images_dir())?)?;
    assert_eq!(record.id, first.id);
    assert!(record.pinned);
    assert_eq!(image::open(&record.content)?.to_rgba8(), pixels.to_rgba8());
    assert_eq!(repo.get_by_id(first.id)?, Some(record));
    let untouched =
        repo.save_pending_image(PendingImage::encode(&pixels, 43, repo.images_dir())?)?;
    assert_eq!(std::path::Path::new(&untouched.content), external);
    Ok(())
}

#[cfg(unix)]
#[test]
fn test_new_history_database_and_profile_are_private() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("profile");
    let database = root.join("history.redb");
    let _repo = ClipboardRepository::open(&database, root.join("images"))?;
    for path in [&database, &root] {
        assert_eq!(std::fs::metadata(path)?.permissions().mode() & 0o077, 0);
    }
    Ok(())
}

#[test]
fn test_repository_neighbors_preserve_each_others_payloads()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    // Reopen with a custom image directory to exercise existing records whose
    // metadata points into the original shared rich-text directory.
    let neighbor_db = root.join("two.redb");
    let original = ClipboardRepository::open(&neighbor_db, root.join("images"))?;
    let old = original.save_rich_text("legacy".into(), Some("<i>legacy</i>"), None)?;
    let old_meta = old.rich_text_meta.as_ref().ok_or("missing legacy HTML")?;
    drop(original);
    // Model a database written before image-directory ownership was recorded.
    std::fs::remove_file(root.join("images/.ropy-database"))?;
    let first = ClipboardRepository::open(&root.join("one.redb"), root.join("images"))?;
    let a = first.save_rich_text("a".into(), Some("<b>a</b>"), None)?;
    let a_meta = a.rich_text_meta.as_ref().ok_or("missing first HTML")?;
    let second = ClipboardRepository::open(&neighbor_db, root.join("images-two"))?;
    assert_eq!(load_rich_text_html(a_meta).as_deref(), Some("<b>a</b>"));
    let b = second.save_rich_text("b".into(), Some("<b>b</b>"), None)?;
    let b_meta = b.rich_text_meta.as_ref().ok_or("missing second HTML")?;
    assert_ne!(
        std::path::Path::new(a_meta.html_path.as_deref().ok_or("missing first path")?).parent(),
        std::path::Path::new(b_meta.html_path.as_deref().ok_or("missing second path")?).parent(),
    );
    first.clear()?;
    assert!(load_rich_text_html(a_meta).is_none());
    assert_eq!(load_rich_text_html(b_meta).as_deref(), Some("<b>b</b>"));
    assert_eq!(
        load_rich_text_html(old_meta).as_deref(),
        Some("<i>legacy</i>")
    );
    second.clear()?;
    assert!(load_rich_text_html(b_meta).is_none());
    assert!(load_rich_text_html(old_meta).is_none());
    Ok(())
}

#[test]
fn test_settings_explicit_path_preserves_recovery_and_serialized_identifiers()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("config.toml");
    let invalid = "[storage\nmax_history_records = broken";
    std::fs::write(&path, invalid)?;
    assert!(Settings::load_from_dir(directory.path()).is_err());
    assert!(Settings::recovery_defaults().save_to_file(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path)?, invalid);

    std::fs::write(&path, "theme = 'Light'\nlanguage = 'zh-CN'\n")?;
    let loaded = Settings::load_from_dir(directory.path())?;
    assert_eq!(loaded.theme, ThemeId::new("ropy-light"));
    assert_eq!(loaded.language, Language::new("zh-CN"));
    loaded.save_to_file(&path)?;
    assert_eq!(
        Settings::load_from_dir(directory.path())?.theme,
        loaded.theme
    );
    Ok(())
}
