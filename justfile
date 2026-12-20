# Guidetone task runner. `just --list` shows all recipes.

set shell := ["bash", "-euo", "pipefail", "-c"]

app := "app"
# Crates that must stay Tauri-free and compile to wasm32-unknown-unknown.
wasm_crates := "-p guidetone-theory-core -p guidetone-chart-model -p guidetone-chart-io"

default:
    @just --list

# Install frontend dependencies (reproducible, from package-lock.json).
setup:
    npm --prefix {{app}} ci

# Run the desktop app with hot reload.
dev:
    npm --prefix {{app}} run tauri dev

# Build the frontend (tauri::generate_context! needs app/dist to exist).
build-web:
    npm --prefix {{app}} run build

# Release build of the desktop app bundle.
build:
    npm --prefix {{app}} run tauri build

# All tests: Rust workspace and Vitest.
test: build-web
    cargo test --workspace --all-targets
    npm --prefix {{app}} test

# All checks: formatting, clippy, wasm guard, ESLint, Prettier, tsc.
lint: build-web
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo check --target wasm32-unknown-unknown {{wasm_crates}}
    npm --prefix {{app}} run lint
    npm --prefix {{app}} run format:check
    npm --prefix {{app}} run typecheck

# Auto-format Rust and TS.
fmt:
    cargo fmt --all
    npm --prefix {{app}} run format

# Regenerate app/src/generated/bindings.ts from the Rust command/type definitions.
bindings:
    cargo test -p guidetone-app --lib export_ts_bindings

# Fail if app/src/generated/bindings.ts is out of date with the Rust types (used in CI).
check-bindings: bindings
    git diff --exit-code -- {{app}}/src/generated
    @test -z "$(git status --porcelain -- {{app}}/src/generated)" || (git status --short -- {{app}}/src/generated; exit 1)
