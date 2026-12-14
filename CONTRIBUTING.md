# Contributing

Fixes, reports and ideas are welcome. For anything large, open an issue first so we can agree on the shape of it.

## Setting up

You need [Rust](https://rustup.rs) and your system's build tools, listed in [the README](README.md#build-it-yourself).

```powershell
git config core.hooksPath scripts/hooks
```

That turns on a check that keeps local paths and keys out of commits.

Run a throwaway copy with the interface read from disk, so a page reload shows your edit:

```powershell
cargo run -p nexus-hub -- serve --home target/dev-home --ui ui
```

## Before you send a change

```powershell
cargo fmt --all
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings -A clippy::unwrap_used
```

```powershell
cargo test --workspace
```

- Add the banner to new source files with `sh scripts/add-header.sh`.
- Add a line to [the edit log](docs/EDITLOG.md).
- Interface text is plain words in sentence case. Use an icon where an icon is enough. No emoji.

## Releases

Maintainers only. `./scripts/release.ps1` builds, signs and publishes the version in `Cargo.toml`, using the matching section of [CHANGELOG.md](CHANGELOG.md) as the notes.

Installed copies only accept updates signed with the project's key. The key is kept outside the repository, at `.nexus-signing/updater.key` in your home folder, or in `TAURI_SIGNING_PRIVATE_KEY`. A fork needs its own key (`cargo tauri signer generate`), its own public key in `tauri.conf.json` and its own update address.
