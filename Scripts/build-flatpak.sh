#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${KOMAFOLD_VERSION:-$(tr -d '[:space:]' < "$ROOT/VERSION")}"
DIST="$ROOT/dist"
BUNDLE_NAME="Komafold-$VERSION-linux-x86_64.flatpak"
REPO_DIR="$ROOT/target/flatpak-repo"
BUILD_DIR="$ROOT/target/flatpak-build"

if [[ ! -x "$ROOT/target/release/komafold" ]]; then
    echo "error: release binary missing at $ROOT/target/release/komafold" >&2
    exit 1
fi

mkdir -p "$DIST"
rm -rf "$REPO_DIR" "$BUILD_DIR"

flatpak-builder \
    --user \
    --disable-rofiles-fuse \
    --force-clean \
    --repo="$REPO_DIR" \
    "$BUILD_DIR" \
    "$ROOT/packaging/flatpak/com.komafold.reader.yml"

flatpak build-bundle \
    "$REPO_DIR" \
    "$DIST/$BUNDLE_NAME" \
    com.komafold.reader

(
    cd "$DIST"
    sha256sum "$BUNDLE_NAME" > "$BUNDLE_NAME.sha256"
)

rm -rf "$REPO_DIR" "$BUILD_DIR"

echo "==> packaged $DIST/$BUNDLE_NAME"
echo "==> checksum $DIST/$BUNDLE_NAME.sha256"
