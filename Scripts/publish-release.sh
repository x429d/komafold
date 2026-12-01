#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${KOMAFOLD_VERSION:-$(tr -d '[:space:]' < "$ROOT/VERSION")}"
TAG="v$VERSION"
ASSET_DIR="${1:-$ROOT/dist}"
REPOSITORY="${GITHUB_REPOSITORY:-$(gh repo view --json nameWithOwner --jq .nameWithOwner)}"
TARGET="${GITHUB_SHA:-$(git -C "$ROOT" rev-parse HEAD)}"

shopt -s nullglob
ASSETS=("$ASSET_DIR"/Komafold-*.zip "$ASSET_DIR"/Komafold-*.tar.gz "$ASSET_DIR"/Komafold-*.flatpak "$ASSET_DIR"/*.sha256)
shopt -u nullglob

if [[ ${#ASSETS[@]} -eq 0 ]]; then
    echo "error: release assets are missing in $ASSET_DIR" >&2
    exit 1
fi

if gh api "repos/$REPOSITORY/git/ref/tags/$TAG" >/dev/null 2>&1; then
    echo "==> $TAG already exists; publishing nightly"
    gh release delete nightly --cleanup-tag -y >/dev/null 2>&1 || true
    gh api -X DELETE "repos/$REPOSITORY/git/refs/tags/nightly" >/dev/null 2>&1 || true
    gh release create nightly "${ASSETS[@]}" \
        --prerelease \
        --target "$TARGET" \
        --title "Nightly" \
        --notes "Automated build from $TARGET."
else
    echo "==> creating $TAG"
    NOTES_FILE="$(mktemp -t komafold-notes)"
    trap 'rm -f "$NOTES_FILE"' EXIT
    "$ROOT/Scripts/release-notes.sh" "$VERSION" > "$NOTES_FILE"
    gh release create "$TAG" "${ASSETS[@]}" \
        --target "$TARGET" \
        --title "Komafold $VERSION" \
        --notes-file "$NOTES_FILE"
fi
