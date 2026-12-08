# AUR packaging

[`ropy-bin`](https://aur.archlinux.org/packages/ropy-bin) packages Ropy's prebuilt Linux release for Arch Linux on `x86_64`. It does not compile Rust code or support ARM64. For other platforms, see the [documentation index](../../docs/README.md).

## Install from AUR

Use the live AUR package, not the historical `0.7.0-1` recipe under `packaging/aur/ropy-bin/` in the Ropy repository.

If you already use an AUR helper, install with one of these commands:

```sh
yay -S ropy-bin
# or
paru -S ropy-bin
```

Without a helper, install Arch's `base-devel` and `git` packages first. Clone the live recipe into a temporary directory as a regular user:

```sh
workdir=$(mktemp -d)
git clone https://aur.archlinux.org/ropy-bin.git "$workdir/ropy-bin" && cd "$workdir/ropy-bin"
```

Review `PKGBUILD` and the other files in that checkout before building. From the AUR checkout, run:

```sh
makepkg -si
```

`makepkg -si` uses pacman to install missing dependencies and the completed package; it may request administrator authentication. Launch Ropy from the application menu or run `ropy --show`.

The package installs the executable to `/usr/bin/ropy`, where Ropy disables in-app installation of updates. Update through the package manager instead. It does not enable autostart, launch the application during installation, or change compositor settings. See the [Wayland guide](../../docs/wayland.md) for desktop-specific setup and capability limits. Global shortcuts through a portal require `xdg-desktop-portal` and a compatible desktop backend; installing the portal alone does not guarantee support.

## Validate before publishing

On the target architecture, install `namcap` and `desktop-file-utils`, then run these commands in the build directory:

```sh
bash -n PKGBUILD
desktop-file-validate ropy.desktop
makepkg --verifysource --force
makepkg --printsrcinfo > .SRCINFO.generated
diff -u .SRCINFO .SRCINFO.generated
namcap PKGBUILD
namcap ropy-bin-*.pkg.tar.zst
```

For an x86_64 clean-chroot build, install Arch's `devtools` and run `extra-x86_64-build`. Check the installed application's menu launch, tray, clipboard capture, activation and package-managed update behavior in an isolated desktop before publishing. See [release acceptance](../../docs/release-acceptance.md) for the GUI validation procedure.

Dependencies include the release ELF's direct dependencies and the dynamically loaded EGL and Wayland libraries. `libglvnd` supplies EGL; a working graphics driver is still required. Inspect the x86_64 release binary again when upgrading rather than assuming their dependency set stays unchanged. Namcap may not recognize dynamically loaded dependencies.

## Publish to AUR

Normal publication is automated by [the AUR workflow](../../.github/workflows/aur.yml). For a manual update, use the [recovery steps below](#update-a-release), not the historical recipe in this repository.

Manual publishing requires an AUR account authorized to maintain `ropy-bin`, its registered SSH public key, and a verified AUR SSH host key. Keep the AUR checkout separate from the Ropy checkout. Do not bypass host verification or commit archives, build directories, or built packages to AUR.

## Update a release

Automated releases run through `.github/workflows/aur.yml` after a stable GitHub Release succeeds, or manually via `workflow_dispatch`. The workflow uses `scripts/generate_aur_pkgbuild.py` to generate `PKGBUILD`, validates and generates `.SRCINFO` inside an `archlinux:base-devel` container, and pushes to `ssh://aur@aur.archlinux.org/ropy-bin.git` using `AUR_SSH_PRIVATE_KEY`. `PKGBUILD` and `.SRCINFO` in this directory remain as the `0.7.0-1` snapshot; future versions are generated directly from the release metadata rather than committed back to this repository.

When updating dependencies or packaging metadata (`depends` in `scripts/generate_aur_pkgbuild.py` or `ropy.desktop`):

1. Inspect the new x86_64 release binary's ELF dependencies and dynamically loaded EGL/Wayland libraries.
2. Submit the generator or `ropy.desktop` change through the contribution workflow.
3. Trigger `.github/workflows/aur.yml` manually (`workflow_dispatch`) to publish the updated package (`pkgrel` increments automatically when `pkgver` is unchanged).

For manual AUR updates or recovery:

1. Confirm that the new GitHub Release contains the x86_64 Linux archive and the tagged source contains `assets/logo.png`.
2. Regenerate `PKGBUILD` locally with `scripts/generate_aur_pkgbuild.py` (or clone `ssh://aur@aur.archlinux.org/ropy-bin.git` and update `pkgver`, `pkgrel`, and checksums; never use `SKIP`).
3. Build and validate the package on Arch Linux, including the installed desktop behavior, and regenerate `.SRCINFO` with `makepkg --printsrcinfo > .SRCINFO`.
4. Review, commit, and push `PKGBUILD`, `.SRCINFO`, and `ropy.desktop` to the AUR repository.

## Historical validation: 0.6.2-1

Version `0.6.2-1` was built from the published GitHub Release in an isolated, rootless Arch bootstrap environment. The official archive SHA-256 is `6e1abc7e0e98cd77d0df4e9d479e422d6c9ad7d60f26cbc1de6c545aa137a025`; the installed binary SHA-256 is `31ce510e0e7f73352cdc10ff8bb8222045464f6264c7b1686f380a2f7a8036e3`. Source checksums, desktop entry validation, generated `.SRCINFO` consistency and the package build passed. Pacman installation and upgrade checks reported 11 files with no altered files. All ELF dependencies resolved.

The installed `/usr/bin/ropy` passed these checks in an authenticated Xvfb/Openbox desktop with private HOME/XDG directories and D-Bus, without accessing the real desktop's clipboard or application data:

- Desktop entry activation and tray Settings, About and Quit actions.
- Clipboard capture, search, copy confirmation and immediate paste, checked against unique markers and the complete destination editor buffer.
- Three-cycle pointer-inside Escape/shortcut regression, the Settings/back/Escape/shortcut path, native window dragging, pinned focus loss/reactivation and unpinned auto-hide.
- Package-managed updater notice, language switching and language persistence after restart. The test desktop includes `noto-fonts-cjk` for Chinese text.
- A real pacman upgrade from `0.6.1-1` to `0.6.2-1`, preserving history and the exact configuration, followed by shortcut and copy/paste checks.

Namcap reports warnings for the intentional x86_64-only source naming, `libgcc` satisfied through `gcc-libs`, and the dynamically loaded EGL/Wayland dependencies. These were reviewed rather than treating a successful namcap exit as a warning-free result.

This validates the packaged application on software-rendered X11. It is not an `extra-x86_64-build` result and does not certify native Wayland, hardware graphics, ARM64, macOS or Windows GUI behavior. The original `0.6.1` GUI blocker is fixed by [#326](https://github.com/StudentWeis/ropy/pull/326); acceptance used the published `0.6.2` bytes, not a branch build.
