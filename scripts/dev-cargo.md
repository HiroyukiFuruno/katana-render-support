## Local Rust dependency cache

From the checkout, run `python3 scripts/dev-cargo.py test` (Python 3.11+, POSIX).
This uses `Cargo.toml` with the checked-in lockfile. You can also run
`check`, `clippy`, or a disposable `build`. Each invocation owns a new
temporary target and removes it on normal exit, including test failure.
Keep reports outside it. Use ordinary Cargo to retain a binary, set a
target directory, collect coverage, or run CI and release checks.

Install sccache 0.21 or newer to reuse compatible registry libraries across
projects. Local and path crates still go to rustc. The 8 GiB disk cache
under `~/.cache/katana/sccache-<os>-<arch>` is shared per host platform.
Existing wrapper settings take precedence. Without sccache, or with
`WORKSPACE_RUST_CACHE=0`, the temporary build runs without this cache.
Run `python3 scripts/test_dev_cargo.py` to check the lifecycle.
