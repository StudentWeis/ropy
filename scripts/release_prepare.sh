#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

cd "$REPO_ROOT"

read_package_version() {
	perl -0777 -ne 'print "$1\n" and exit if /\[package\]\n(?:.*\n)*?version\s*=\s*"([^"]+)"/m' Cargo.toml
}

if [[ "${DRY_RUN:-false}" == "true" ]]; then
	echo "Skipping release preparation during cargo release dry-run."
	exit 0
fi

release_version="${NEW_VERSION:-$(read_package_version)}"

if [[ -z "$release_version" ]]; then
	echo "Error: failed to resolve release version from Cargo.toml" >&2
	exit 1
fi

# Refuse before this hook mutates files. cargo-release may already have bumped
# the package version; cancellation must report failure to stop its next steps.
if ! read -p "Continue with release? [Y/n] " -n 1 -r confirm; then
	echo -e "\nRelease cancelled."
	exit 1
fi
confirm="${confirm:-y}"
if [[ ! "$confirm" =~ ^[Yy]$ ]]; then
	echo -e "\nRelease cancelled."
	exit 1
fi
echo -e "\nRelease confirmed, continuing..."

# Sync version to [package.metadata.bundle.bin.ropy]
perl -i -0777 -pe "s/(\[package\.metadata\.bundle\.bin\.ropy\]\n(?:.*\n)*?version\s*=\s*\").*?\"/\${1}$release_version\"/m" Cargo.toml

# Check code formatting, linting, and tests before release
./scripts/precheck.sh

# Promote ## Unreleased entries in CHANGELOG.md to the new release section
python3 - "$release_version" <<'PY'
import datetime
import re
import sys
from pathlib import Path

version = sys.argv[1]
changelog = Path("CHANGELOG.md")
if not changelog.is_file():
    sys.exit("Error: CHANGELOG.md not found.")

text = changelog.read_text(encoding="utf-8")
release_heading = re.compile(
    rf"^##\s+(?:\[v?{re.escape(version)}\](?:\([^)]*\))?|v?{re.escape(version)})(?:\s[^\n]*)?$",
    re.MULTILINE,
)
existing = release_heading.search(text)
if existing:
    rest = text[existing.end():]
    next_heading = re.search(r"^##\s+", rest, re.MULTILINE)
    body = (rest[:next_heading.start()] if next_heading else rest).strip()
    if not body:
        sys.exit(f"Error: CHANGELOG.md section for {version} is empty.")
    sys.exit(0)

unreleased = re.search(r"^##\s+\[?Unreleased\]?\s*$", text, re.MULTILINE)
if not unreleased:
    sys.exit(
        f"Error: CHANGELOG.md must contain a '## Unreleased' or '## [{version}]' section."
    )

after_unreleased = text[unreleased.end():]
next_section = re.search(r"^##\s+", after_unreleased, re.MULTILINE)
section_end = unreleased.end() + next_section.start() if next_section else len(text)
entries = text[unreleased.end():section_end].strip()
if not entries:
    sys.exit(
        f"Error: '## Unreleased' in CHANGELOG.md has no entries for {version}; "
        "add user-visible release notes before running release preparation."
    )

today = datetime.date.today().isoformat()
prefix = text[:unreleased.start()]
suffix = text[section_end:].lstrip("\n")
updated = f"{prefix}## Unreleased\n\n## [{version}] - {today}\n\n{entries}\n"
if suffix:
    updated += f"\n{suffix}"
if not updated.endswith("\n"):
    updated += "\n"
changelog.write_text(updated, encoding="utf-8")
PY

# Verify dist plan
dist plan
