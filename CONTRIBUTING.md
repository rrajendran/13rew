# Contributing to 13rew

13rew is a [Tauri 2](https://tauri.app) app: a vanilla-JS frontend (`src/renderer`) and a Rust backend (`src-tauri`).

## Setup

Prerequisites: Node 22+, Rust (stable, 1.90+), Xcode Command Line Tools, Homebrew.

```bash
npm install
npm run tauri:dev      # run the app (dev builds never touch the updater)
```

Use a throwaway data directory so development never edits your real settings:

```bash
REW13_DATA_DIR=/tmp/13rew-dev npm run tauri:dev    # debug builds only
```

## Tests

```bash
npm test               # JS (node:test) + Rust (unit, process-runner, IPC command tests)
npm run lint:rust      # cargo fmt --check + clippy -D warnings
node scripts/check-version.mjs
```

## Architecture in one minute

- **Frontend** talks to the backend only through `src/renderer/js/tauri-bridge.js`, which exposes the
  same `window.brewAPI` / `window.brewV2` surface the old Electron preload did.
- **Backend** commands are in `src-tauri/src/commands/`, logic in `services/`, OS integration in `platform/`.
- Adding a command requires **three** edits (a test fails if one is missed):
  1. the `#[tauri::command]` function,
  2. `generate_handler![…]` in `src-tauri/src/lib.rs` **and** `COMMANDS` in `src-tauri/build.rs`,
  3. `allow-<command-name>` in `src-tauri/capabilities/default.json`.
- Never pass frontend strings to brew without `services/validate.rs`; brew is spawned directly (no shell).

## Git workflow

- Branch from `develop`: `feature/<topic>` or `bugfix/<topic>`; open a PR into `develop`.
- `main` is production; releases are cut from it (see [docs/RELEASING.md](docs/RELEASING.md)).
- PRs need green CI. Label them (`feature`, `bug`, `breaking-change`, `security`, …) for release notes.
- [Conventional commits](https://www.conventionalcommits.org):

```
feat: add clipboard history search
fix: resolve application startup issue
refactor: migrate filesystem service to rust
build: configure tauri production packaging
ci: add release workflow
```
