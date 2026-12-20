# Guidetone

Jazz chord charts: sections and progressions, substitution and extension suggestions,
piano voicings and guitar fingerings. Tauri 2 + React/TypeScript, with a Rust theory core.
See [CLAUDE.md](CLAUDE.md) for architecture and conventions.

## Prerequisites

- Rust stable (pinned via `rust-toolchain.toml`, includes the `wasm32-unknown-unknown` target)
- Node 22+ and npm
- [`just`](https://github.com/casey/just) (`cargo install just`, `brew install just`, or your package manager)
- Linux only: `sudo apt install libwebkit2gtk-4.1-dev libsoup-3.0-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev build-essential pkg-config`

## Tasks

```sh
just setup      # npm ci in app/
just dev        # run the desktop app with hot reload
just test       # cargo test + vitest
just lint       # fmt check, clippy -D warnings, wasm guard, eslint, prettier, tsc
just fmt        # format everything
just bindings   # regenerate app/src/generated/bindings.ts from Rust types (tauri-specta)
```

`app/src/generated/bindings.ts` is generated: never edit it by hand. Commit it after `just bindings`;
CI fails if it is stale.

## License

[MIT](LICENSE)
