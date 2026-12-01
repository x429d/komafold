# Contributing to Komafold

Thanks for helping improve Komafold. Keep changes focused, tested, and consistent with the Rust/Rune codebase.

## Build and test

```bash
RUSTFLAGS="-D warnings" cargo build --release
cargo test
cargo fmt --check
./Scripts/build-app.sh
```

The project avoids unnecessary dependencies and makes zero network requests. Do not add a new crate without discussing it in an issue first.

## Style

- Clean idiomatic Rust (edition 2024). Keep UI rendering declarative in `src/ui/` and business logic testable in `src/core/` and `src/state/`.
- Comments explain why, not what. No commented-out code, author banners, or unreferenced work items.
- Run `cargo fmt --check` before opening a PR (`cargo fmt` to format).
- User-visible strings belong in `src/core/localization.rs`, with both English and Russian entries.

## Commits

Use Conventional Commits: `fix:`, `refactor:`, `style:`, `docs:`, `ci:`, `test:`, `chore:`. Keep one concern per commit. A behavior change needs a regression test.

## Pull requests

- Describe the problem and the fix.
- Add or update tests for behavior changes.
- Keep the release build warning-free and the full test suite green.
- Do not include generated build products, screenshots of private libraries, or personal paths.
- By submitting a pull request you agree to license your contribution under the MIT License.

## Reporting bugs

Use the bug report template and include the OS and version, steps to reproduce, and whether the problem happens with a folder-based library. Remove personal folder names and paths from screenshots and logs.
