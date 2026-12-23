#!/usr/bin/env bash
# Points the Homebrew cask (Casks/diskmark.rb) at a published release.
# Usage: scripts/update-cask.sh VERSION SHA256_OF_ZIP
set -euo pipefail

if [[ $# -ne 2 || ! "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || ! "$2" =~ ^[0-9a-f]{64}$ ]]; then
    sed -n '2,3p' "$0" >&2
    exit 64
fi
cask="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/Casks/diskmark.rb"
sed -i '' -e "s/^  version \".*\"/  version \"$1\"/" -e "s/^  sha256 \".*\"/  sha256 \"$2\"/" "$cask"
grep -q "version \"$1\"" "$cask" && grep -q "sha256 \"$2\"" "$cask"
