## Summary

Describe the problem and the change.

## Tests

- [ ] `RUSTFLAGS="-D warnings" cargo build --release`
- [ ] `RUSTFLAGS="-D warnings" cargo test`
- [ ] `cargo fmt --check`
- [ ] Added or updated a regression test for a behavior change

## Checklist

- [ ] The change is focused and the commits are atomic.
- [ ] No unnecessary dependencies or network access.
- [ ] User-visible strings are in `src/core/localization.rs` with English and Russian entries.
- [ ] No personal paths, secrets, or private library screenshots.
- [ ] Documentation and CHANGELOG are updated when needed.
