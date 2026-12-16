# CLAUDE.md

The crate `mettr` (mettr is always lower case): mettr for Rust, a client
for any Rust app, async or not. Part of the mettr project folder
(`~/Projects/mettr`): the app is `../www` (read its CLAUDE.md and
`docs/spec.md`, section 6, for what an SDK does at each level; this one is
L1, the client, as `../php` is).

- Public, MIT. Repo `mettrhq/mettr-rust`, crates.io `mettr`.
- Rust 1.85+ (ureq's). Three dependencies: serde, serde_json, ureq (rustls,
  its own roots). No async runtime is asked for: a thread named `mettr`
  sends what is queued (`Shared::work`), one sender at a time
  (`Queue::sending`), so `flush` and the thread keep the order.
- Never panics into the app (locks outlive a poisoning, `on_error` is
  caught), never follows a redirect (the key stays with mettr), never puts
  an event or the key in an error or in `Debug`. A batch that failed is
  dropped and told, as in the other SDKs.
- `sdk-contract.json` is a copy of the app's
  `resources/sdk-contract.json`; `tests/contract.rs` holds `contract.rs`
  to what this crate uses of it. Copy it again when the app's changes.
- The README is the crate's docs (`lib.rs`), its examples are tests.
- Gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `cargo llvm-cov --fail-under-lines 100`, and
  `cargo +1.85 test`. Rust is Homebrew's `rustup` (keg-only):
  `PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Later: middleware (L2) for Axum and any tower service, Actix; a crate
  `mettr-laravel` for Laravel Rust once it reaches 1.0.

## Working with the user

Same rules as the app: reply in Russian; code, docs and commits in English;
never `git push` or publish (the user's); commit on `main` after each
logical block, Conventional Commits, no Claude attribution; Edit tool for
edits.
