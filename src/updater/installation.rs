//! Installation ownership and update artifact selection.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Installation {
    Standalone(PathBuf),
    Bundle(PathBuf),
    Managed,
}

#[cfg(target_os = "macos")]
const HOMEBREW_CASKROOM_ROOTS: [&str; 2] =
    ["/opt/homebrew/Caskroom/ropy", "/usr/local/Caskroom/ropy"];

impl Installation {
    pub(crate) fn current() -> Result<Self, super::errors::UpdateError> {
        Ok(Self::detect(&std::env::current_exe()?))
    }

    pub(crate) fn detect(exe: &Path) -> Self {
        Self::detect_with_caskrooms(exe, &Self::default_caskroom_roots())
    }

    #[cfg(target_os = "macos")]
    fn default_caskroom_roots() -> Vec<PathBuf> {
        let mut roots = Vec::with_capacity(HOMEBREW_CASKROOM_ROOTS.len() + 1);
        if let Some(prefix) = std::env::var_os("HOMEBREW_PREFIX").filter(|v| !v.is_empty()) {
            roots.push(PathBuf::from(prefix).join("Caskroom/ropy"));
        }
        for root in HOMEBREW_CASKROOM_ROOTS {
            let candidate = PathBuf::from(root);
            if !roots.contains(&candidate) {
                roots.push(candidate);
            }
        }
        roots
    }

    #[cfg(not(target_os = "macos"))]
    const fn default_caskroom_roots() -> Vec<PathBuf> {
        Vec::new()
    }

    fn detect_with_caskrooms(exe: &Path, caskroom_roots: &[PathBuf]) -> Self {
        if exe
            .parent()
            .is_some_and(|parent| parent.join(".ropy-managed").exists())
        {
            return Self::Managed;
        }
        let text = exe
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        if text.contains("/scoop/apps/")
            || text.contains("/cellar/")
            || text.contains("/caskroom/")
            || text.contains("/nix/store/")
            || text.starts_with("/usr/bin/")
            || text.starts_with("/usr/lib/")
            || text.starts_with("/snap/")
            || text.starts_with("/app/")
        {
            return Self::Managed;
        }
        if let Some(bundle) = exe
            .ancestors()
            .find(|path| path.extension().is_some_and(|ext| ext == "app"))
        {
            // Package publishers can opt out when their bundle lives outside
            // the package manager's own installation prefix.
            if bundle.join("Contents/.ropy-managed").exists()
                || Self::is_linked_from_caskroom(bundle, caskroom_roots)
            {
                return Self::Managed;
            }
            return Self::Bundle(bundle.to_path_buf());
        }
        Self::Standalone(exe.to_path_buf())
    }

    fn is_linked_from_caskroom(bundle: &Path, caskroom_roots: &[PathBuf]) -> bool {
        let Ok(canonical_bundle) = std::fs::canonicalize(bundle) else {
            return false;
        };
        for root in caskroom_roots {
            let Ok(versions) = std::fs::read_dir(root) else {
                continue;
            };
            for version in versions.flatten() {
                if version.file_name() == ".metadata"
                    || !version.file_type().is_ok_and(|ft| ft.is_dir())
                {
                    continue;
                }
                let Ok(entries) = std::fs::read_dir(version.path()) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    let is_app_link = entry.file_type().is_ok_and(|ft| ft.is_symlink())
                        && path.extension().is_some_and(|ext| ext == "app");
                    if is_app_link
                        && std::fs::canonicalize(&path)
                            .is_ok_and(|target| target == canonical_bundle)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub(crate) const fn is_bundle(&self) -> bool {
        matches!(self, Self::Bundle(_))
    }

    pub(crate) fn target(&self) -> Result<&Path, super::errors::UpdateError> {
        match self {
            Self::Standalone(path) | Self::Bundle(path) => Ok(path),
            Self::Managed => Err(super::errors::UpdateError::ManagedInstallation),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[rstest::rstest]
    #[case("C:\\Users\\me\\scoop\\apps\\ropy\\0.5.6\\ropy.exe")]
    #[case("/opt/homebrew/Cellar/ropy/0.5.6/bin/ropy")]
    #[case("/usr/bin/ropy")]
    fn test_installation_managed_path_rejects_replacement(#[case] path: &str) {
        assert!(Installation::detect(Path::new(path)).target().is_err());
    }
    #[test]
    #[expect(clippy::unwrap_used)]
    fn test_installation_external_marker_blocks_custom_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let executable = dir.path().join("ropy");
        std::fs::write(dir.path().join(".ropy-managed"), b"").unwrap();
        assert_eq!(Installation::detect(&executable), Installation::Managed);
    }

    #[test]
    #[expect(clippy::unwrap_used)]
    fn test_installation_homebrew_bundle_marker_rejects_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let contents = dir.path().join("Ropy.app/Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        std::fs::write(contents.join(".ropy-managed"), b"").unwrap();
        let installation = Installation::detect(&contents.join("MacOS/ropy"));
        assert_eq!(installation, Installation::Managed);
        assert!(installation.target().is_err());
    }

    #[test]
    #[expect(clippy::unwrap_used)]
    fn test_installation_bundle_targets_whole_app() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("Ropy.app");
        assert_eq!(
            Installation::detect(&bundle.join("Contents/MacOS/ropy")),
            Installation::Bundle(bundle)
        );
    }

    #[cfg(unix)]
    #[test]
    #[expect(clippy::unwrap_used)]
    fn test_installation_homebrew_caskroom_symlink_rejects_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("Applications/Ropy.app");
        let exe = bundle.join("Contents/MacOS/ropy");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();

        let caskroom = dir.path().join("Caskroom/ropy");
        let version_dir = caskroom.join("0.7.3");
        std::fs::create_dir_all(&version_dir).unwrap();
        std::os::unix::fs::symlink(&bundle, version_dir.join("Ropy.app")).unwrap();

        let installation = Installation::detect_with_caskrooms(&exe, &[caskroom]);
        assert_eq!(installation, Installation::Managed);
        assert!(installation.target().is_err());
    }

    #[cfg(unix)]
    #[test]
    #[expect(clippy::unwrap_used)]
    fn test_installation_unrelated_caskroom_symlink_keeps_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let managed_bundle = dir.path().join("Applications/Ropy.app");
        std::fs::create_dir_all(managed_bundle.join("Contents/MacOS")).unwrap();

        let standalone_bundle = dir.path().join("Standalone/Ropy.app");
        let standalone_exe = standalone_bundle.join("Contents/MacOS/ropy");
        std::fs::create_dir_all(standalone_exe.parent().unwrap()).unwrap();
        std::fs::write(&standalone_exe, b"").unwrap();

        let caskroom = dir.path().join("Caskroom/ropy");
        let version_dir = caskroom.join("0.7.3");
        std::fs::create_dir_all(&version_dir).unwrap();
        std::os::unix::fs::symlink(&managed_bundle, version_dir.join("Ropy.app")).unwrap();

        assert_eq!(
            Installation::detect_with_caskrooms(&standalone_exe, &[caskroom]),
            Installation::Bundle(standalone_bundle)
        );
    }
}
