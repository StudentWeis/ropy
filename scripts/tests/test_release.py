"""Exercise release packaging without compiling Ropy or publishing a release."""

import hashlib
import tarfile
import json
import os
import plistlib
import shutil
from pathlib import Path
import subprocess
import tempfile
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[2]


class ReleaseTests(unittest.TestCase):
    def test_macos_arm64_release_overrides_retired_dist_runner(self):
        with (ROOT / "dist-workspace.toml").open("rb") as source:
            dist = tomllib.load(source)["dist"]
        self.assertEqual(
            dist.get("github-custom-runners", {}).get("aarch64-apple-darwin"),
            "macos-latest",
            "Use the supported ARM64 image, not cargo-dist's retired macos-14 default",
        )

    def test_macos_bundle_declares_accessory_application(self):
        with (ROOT / "Cargo.toml").open("rb") as manifest:
            macos = tomllib.load(manifest)["package"]["metadata"]["bundle"]["macos"]
        fragments = macos.get("info_plist_exts", [])
        contents = "".join((ROOT / path).read_text() for path in fragments)
        metadata = plistlib.loads(
            f'<plist version="1.0"><dict>{contents}</dict></plist>'.encode()
        )
        self.assertIs(metadata.get("LSUIElement"), True)

    def test_bundle_macos_settings_use_supported_schema(self):
        with (ROOT / "Cargo.toml").open("rb") as manifest:
            bundle = tomllib.load(manifest)["package"]["metadata"]["bundle"]
        self.assertNotIn("osx_minimum_system_version", bundle)
        self.assertEqual(bundle["macos"]["minimum_system_version"], "10.15")

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.work = Path(self.temp.name)
        self.bin = self.work / "bin"
        self.bin.mkdir()
        self.env = dict(os.environ, PATH=f"{self.bin}:{os.environ['PATH']}")

    def command(self, name, body):
        path = self.bin / name
        if name == "cargo":
            body = '''if [[ "$1" == metadata ]]; then
printf '{"target_directory":"%s"}\\n' "${BUNDLE_TEST_TARGET_DIR:-$PWD/target}"
exit 0
fi
''' + body
        path.write_text("#!/bin/bash\nset -eu\n" + body)
        path.chmod(0o755)

    def bundle(self, target):
        return subprocess.run(
            ["bash", str(ROOT / "scripts/build_macos_dmg.sh"), target],
            cwd=self.work, env=self.env, capture_output=True, text=True,
        )

    def prepare_release_fixture(self, changelog_text, version="0.1.1"):
        scripts = self.work / "scripts"
        scripts.mkdir(exist_ok=True)
        shutil.copyfile(ROOT / "scripts/release_prepare.sh", scripts / "release_prepare.sh")
        manifest = self.work / "Cargo.toml"
        original = '[package]\nversion = "0.1.0"\n[package.metadata.bundle.bin.ropy]\nversion = "0.1.0"\n'
        manifest.write_text(original)
        changelog = self.work / "CHANGELOG.md"
        changelog.write_text(changelog_text)
        precheck = scripts / "precheck.sh"
        precheck.write_text('#!/bin/sh\nprintf "%s\\n" preparation >> steps\n')
        precheck.chmod(0o755)
        self.command("dist", 'printf "%s\\n" plan >> steps\n')
        (self.work / "steps").unlink(missing_ok=True)
        env = dict(self.env, NEW_VERSION=version, DRY_RUN="false")
        return scripts / "release_prepare.sh", manifest, original, changelog, env

    def test_release_preparation_confirmation_controls_mutations_and_exit(self):
        initial_changelog = (
            "# Changelog\n\n"
            "## Unreleased\n\n"
            "### Bug fixes\n\n"
            "- Tray menu now restores window focus.\n\n"
            "## [0.1.0] - 2026-01-01\n\n"
            "### New features\n\n"
            "- Add clipboard history.\n"
        )
        for answer in ("n", "N", "", "y", "\n"):
            with self.subTest(answer=answer):
                script, manifest, original, changelog, env = self.prepare_release_fixture(
                    initial_changelog
                )
                result = subprocess.run(
                    ["bash", str(script)], cwd=self.work,
                    env=env, input=answer, capture_output=True, text=True,
                )
                if answer in ("y", "\n"):
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertIn('version = "0.1.1"', manifest.read_text())
                    updated = changelog.read_text()
                    self.assertIn("## Unreleased\n\n## [0.1.1] - ", updated)
                    self.assertIn("- Tray menu now restores window focus.\n\n## [0.1.0] - 2026-01-01\n", updated)
                    self.assertEqual((self.work / "steps").read_text().splitlines(),
                                     ["preparation", "plan"])
                else:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertEqual(manifest.read_text(), original)
                    self.assertEqual(changelog.read_text(), initial_changelog)
                    self.assertFalse((self.work / "steps").exists())

    def test_release_preparation_rejects_empty_unreleased_changelog(self):
        empty_changelog = "# Changelog\n\n## Unreleased\n\n## [0.1.0] - 2026-01-01\n"
        script, _, _, changelog, env = self.prepare_release_fixture(empty_changelog)
        result = subprocess.run(
            ["bash", str(script)], cwd=self.work,
            env=env, input="y", capture_output=True, text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Unreleased", result.stderr)
        self.assertEqual(changelog.read_text(), empty_changelog)
        self.assertEqual((self.work / "steps").read_text().splitlines(), ["preparation"])

    def test_release_preparation_preserves_existing_release_section(self):
        precooked = (
            "# Changelog\n\n"
            "## Unreleased\n\n"
            "## [0.1.1] - 2026-02-01\n\n"
            "### Bug fixes\n\n"
            "- Tray menu now restores window focus.\n"
        )
        script, _, _, changelog, env = self.prepare_release_fixture(precooked)
        result = subprocess.run(
            ["bash", str(script)], cwd=self.work,
            env=env, input="y", capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(changelog.read_text(), precooked)
        self.assertEqual((self.work / "steps").read_text().splitlines(), ["preparation", "plan"])

    def test_version_dry_run_selects_only_the_desktop_package(self):
        self.command("cargo", "printf '%s\\n' \"$@\"\n")
        result = subprocess.run(
            ["bash", str(ROOT / "scripts/update_version.sh"), "patch"],
            cwd=self.work, env=self.env, capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        args = result.stdout.splitlines()
        self.assertIn("--package", args)
        self.assertEqual(args[args.index("--package") + 1], "ropy")
        self.assertIn("--no-verify", args)
        self.assertNotIn("--execute", args)

    def test_dmg_builds_locked_then_bundles_exact_prebuilt_binary(self):
        target = "aarch64-apple-darwin"
        self.env["BUNDLE_TEST_TARGET_DIR"] = str(self.work / "custom target")
        self.command("cargo", '''
printf '%s\\n' "$*" >> cargo-commands
if [[ "$1" == build ]]; then
  [[ "$*" == "build --locked --package ropy --release --target aarch64-apple-darwin" ]]
  mkdir -p "$BUNDLE_TEST_TARGET_DIR/aarch64-apple-darwin/release"
  printf fresh > "$BUNDLE_TEST_TARGET_DIR/aarch64-apple-darwin/release/ropy"
  exit 0
fi
[[ "$1" == bundle ]]
while [[ "$1" != --binary-path ]]; do shift; done
[[ "$2" == "$BUNDLE_TEST_TARGET_DIR/aarch64-apple-darwin/release/ropy" ]]
app="$BUNDLE_TEST_TARGET_DIR/aarch64-apple-darwin/release/bundle/osx/Ropy.app"
mkdir -p "$app"
cp "$2" "$app/binary"
''')
        self.command("hdiutil", "exit 0\n")
        result = self.bundle(target)
        self.assertEqual(result.returncode, 0, result.stderr)
        commands = (self.work / "cargo-commands").read_text().splitlines()
        self.assertEqual(len(commands), 2)
        self.assertTrue(commands[0].startswith("build --locked "))
        self.assertTrue(commands[1].startswith("bundle --package ropy "))
        with tarfile.open(self.work / f"target/distrib/ropy-{target}-app.tar.xz") as archive:
            self.assertEqual(archive.extractfile("Ropy.app/binary").read(), b"fresh")

    def test_dmg_locked_build_failure_does_not_bundle(self):
        self.command("cargo", '[[ "$1" == build ]] || exit 99\nexit 7\n')
        result = self.bundle("aarch64-apple-darwin")
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertFalse((self.work / "target/distrib").exists())

    def test_dmg_selected_target_ignores_other_architecture(self):
        for target in ("aarch64-apple-darwin", "x86_64-apple-darwin"):
            with self.subTest(target=target):
                other = self.work / "target/stale/release/bundle/osx/Ropy.app"
                other.mkdir(parents=True, exist_ok=True)
                (other / "binary").write_text("wrong architecture")
                self.command("cargo", '''
if [[ "$1" == build ]]; then exit 0; fi
[[ "$1" == bundle && "$2" == --package && "$3" == ropy ]]
while [[ "$1" != "--target" ]]; do shift; done
bundle="target/$2/release/bundle/osx/Ropy.app"
mkdir -p "$bundle"
printf '%s' "$2" > "$bundle/binary"
''')
                self.command("hdiutil", '''
while [[ "$1" != "-srcfolder" ]]; do shift; done
stage="$2"
[[ "$(readlink "$stage/Applications")" == /Applications ]]
printf '%s' "$stage" > stage-path
cp "$stage/Ropy.app/binary" "${@: -1}"
''')
                result = self.bundle(target)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(
                    (self.work / f"target/distrib/ropy-{target}.dmg").read_text(), target
                )
                self.assertFalse(Path((self.work / "stage-path").read_text()).exists())

    def test_bundle_update_archive_contains_complete_application_and_checksum(self):
        self.command("cargo", '''
mkdir -p target/aarch64-apple-darwin/release/bundle/osx/Ropy.app/Contents/MacOS
printf binary > target/aarch64-apple-darwin/release/bundle/osx/Ropy.app/Contents/MacOS/ropy
printf metadata > target/aarch64-apple-darwin/release/bundle/osx/Ropy.app/Contents/Info.plist
''')
        self.command("hdiutil", "exit 0\n")
        # Observe the real compressor, including inherited options that would
        # otherwise change release size or resource use on a developer machine.
        self.env["REAL_XZ"] = shutil.which("xz")
        self.env["XZ_OPT"] = "-0"
        self.env["XZ_DEFAULTS"] = "-T0"
        self.command("xz", '''
printf '%s\\n' "$*" > xz-args
printf '%s|%s' "${XZ_OPT-unset}" "${XZ_DEFAULTS-unset}" > xz-env
exec "$REAL_XZ" "$@"
''')
        result = self.bundle("aarch64-apple-darwin")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.work / "xz-args").read_text().strip(), "-9 -T1")
        self.assertEqual((self.work / "xz-env").read_text(), "|")
        archive = self.work / "target/distrib/ropy-aarch64-apple-darwin-app.tar.xz"
        with tarfile.open(archive) as payload:
            self.assertEqual(payload.extractfile("Ropy.app/Contents/Info.plist").read(), b"metadata")
            self.assertEqual(payload.extractfile("Ropy.app/Contents/MacOS/ropy").read(), b"binary")
        checksum = Path(str(archive) + ".sha256").read_text().split()[0]
        self.assertEqual(checksum, hashlib.sha256(archive.read_bytes()).hexdigest())

    def test_bundle_compression_failure_does_not_publish_checksum(self):
        self.command("cargo", '''
mkdir -p target/aarch64-apple-darwin/release/bundle/osx/Ropy.app
printf binary > target/aarch64-apple-darwin/release/bundle/osx/Ropy.app/binary
''')
        self.command("hdiutil", "exit 0\n")
        self.command("xz", 'printf partial\nexit 7\n')
        result = self.bundle("aarch64-apple-darwin")
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertFalse((self.work / "target/distrib/ropy-aarch64-apple-darwin-app.tar.xz.sha256").exists())

    def test_dmg_custom_target_directory_ignores_stale_default_bundle(self):
        target = "aarch64-apple-darwin"
        stale = self.work / f"target/{target}/release/bundle/osx/Ropy.app"
        stale.mkdir(parents=True)
        (stale / "binary").write_text("old application")
        self.env["BUNDLE_TEST_TARGET_DIR"] = str(self.work / "custom target")
        self.command("cargo", '''
while [[ "$1" != "--target" ]]; do shift; done
bundle="$BUNDLE_TEST_TARGET_DIR/$2/release/bundle/osx/Ropy.app"
mkdir -p "$bundle"
printf 'current application' > "$bundle/binary"
''')
        self.command("hdiutil", '''
while [[ "$1" != "-srcfolder" ]]; do shift; done
cp "$2/Ropy.app/binary" "${@: -1}"
''')
        result = self.bundle(target)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            (self.work / f"target/distrib/ropy-{target}.dmg").read_text(),
            "current application",
        )
        with tarfile.open(self.work / f"target/distrib/ropy-{target}-app.tar.xz") as archive:
            self.assertEqual(archive.extractfile("Ropy.app/binary").read(), b"current application")

    def test_dmg_missing_bundle_fails_without_using_stale_output(self):
        other = self.work / "target/stale/release/bundle/osx/Ropy.app"
        other.mkdir(parents=True)
        self.command("cargo", "exit 0\n")
        result = self.bundle("aarch64-apple-darwin")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Ropy.app", result.stderr)

    def test_dmg_image_failure_removes_staging_directory(self):
        self.command("cargo", '''
mkdir -p target/aarch64-apple-darwin/release/bundle/osx/Ropy.app
''')
        self.command("hdiutil", '''
while [[ "$1" != "-srcfolder" ]]; do shift; done
printf '%s' "$2" > stage-path
exit 7
''')
        result = self.bundle("aarch64-apple-darwin")
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertFalse(Path((self.work / "stage-path").read_text()).exists())

    def manifest(self, archives=None):
        plan = self.work / "plan.json"
        if archives is None:
            archives = ["ropy-aarch64-apple-darwin.tar.xz", "ropy-x86_64-pc-windows-msvc.zip"]
        plan.write_text(json.dumps({"releases": [{"app_name": "ropy", "artifacts": archives}]}))
        notes = self.work / "notes.txt"
        notes.write_text('Release "notes"\n第二行\n')
        return subprocess.run(
            ["bash", str(ROOT / "scripts/generate_update_manifest.sh"),
             str(self.work), "StudentWeis/ropy", "v0.5.5", str(notes),
             str(self.work / "latest.json"), str(plan)], capture_output=True, text=True,
        )

    def test_manifest_archives_preserve_updater_contract(self):
        names = ["ropy-aarch64-apple-darwin.tar.xz", "ropy-aarch64-apple-darwin-app.tar.xz",
                 "ropy-x86_64-pc-windows-msvc.zip"]
        for name in names:
            (self.work / name).write_bytes(b"archive")
            (self.work / f"{name}.sha256").write_text("checksum")
        (self.work / "ropy-aarch64-apple-darwin.dmg").write_bytes(b"dmg")
        result = self.manifest()
        self.assertEqual(result.returncode, 0, result.stderr)
        manifest = json.loads((self.work / "latest.json").read_text())
        self.assertEqual(manifest["tag_name"], "v0.5.5")
        self.assertEqual(manifest["body"], 'Release "notes"\n第二行\n')
        self.assertEqual({asset["name"] for asset in manifest["assets"]},
                         set(names) | {f"{name}.sha256" for name in names})
        for asset in manifest["assets"]:
            self.assertEqual(asset["size"], (self.work / asset["name"]).stat().st_size)
            self.assertEqual(asset["browser_download_url"],
                             f"https://github.com/StudentWeis/ropy/releases/download/v0.5.5/{asset['name']}")

    def test_manifest_missing_checksum_fails(self):
        windows = "ropy-x86_64-pc-windows-msvc.zip"
        (self.work / windows).write_bytes(b"archive")
        result = self.manifest([windows])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Missing checksum", result.stderr)

    def test_manifest_missing_archives_fails(self):
        result = self.manifest([])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("No update archives", result.stderr)

    def test_manifest_partial_platform_set_fails_before_writing(self):
        windows = "ropy-x86_64-pc-windows-msvc.zip"
        (self.work / windows).write_bytes(b"archive")
        (self.work / f"{windows}.sha256").write_text("checksum")
        result = self.manifest()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Missing update archive", result.stderr)
        self.assertFalse((self.work / "latest.json").exists())


if __name__ == "__main__":
    unittest.main()
