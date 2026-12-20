# Migration report — Electron 28 → Tauri 2

Branch: `tauri`. Scope decisions: **macOS only** (Homebrew is the product), final Electron *bridge* release
for the upgrade path, unsigned until Apple certificates exist, Rust + JS-shim tests (no full UI automation).

## Status legend
✅ done and verified by an automated test or a real run · 🟡 implemented, **not yet verified end-to-end** · ⛔ not done

## Completed

| Area | Status | Evidence |
|---|---|---|
| Tauri 2 foundation, identifier/version/identity preserved | ✅ | `tauri build` produces `.app`, `.dmg`, signed updater bundle |
| All 25 IPC channels ported to Rust commands, same renderer API | ✅ | 11 IPC tests through Tauri's own argument deserialisation + 9 bridge tests |
| Brew runner: streaming, inactivity timeout, **process-group kill** | ✅ | 7 integration tests against a fake `brew` (incl. grandchild kill) |
| Settings/log store, same `config.json` | ✅ | Unit tests load an Electron-format file; a real launch left the user's 211 KB config byte-identical |
| Input validation / command allow-list / least-privilege capability | ✅ | Unit + IPC tests; repo-invariant tests (3-way command list sync, no fs/shell permissions, no key in tree) |
| Real app starts, renderer loads, calls backend through the real ACL | ✅ | Release + debug build run against a fake `brew`: the renderer's `brew --version` call was observed |
| Update service + About UI (check, notes, progress, ready, install, retry) | ✅ logic / 🟡 end-to-end | State machine + UI tests; signed bundle produced; real update untested (see below) |
| Tray, background mode, launch-at-login, notifications | 🟡 | Compiles/starts; tray menu & toggles not clicked through |
| CI (`ci.yml`), internal build, release, release-draft workflows; version & release verification scripts | ✅ scripts / 🟡 workflows | Scripts unit-tested; YAML parses; workflows have **never run** (need a push to GitHub) |
| Docs: architecture, API mapping, assessment, releasing, contributing | ✅ | — |
| Electron removed: sources, deps (lockfile has none), build config, workflow | ✅ | `npm ls` = tauri CLI + d3 (dev only) |

## Performance (measured on this Mac — Intel, macOS, one run each, same fake-brew harness)

| | Electron 28 (main branch code) | Tauri 2 (release build) |
|---|---|---|
| Runtime shipped in the app | **223 MB** (`Electron.app`, before our code) | **5.9 MB** binary |
| Installer | not built (Electron runtime alone is 223 MB) | **DMG 5.9 MB**, `.app` 7.5 MB, updater bundle 4.4 MB |
| Idle memory, app processes | 369 MB (4 processes) | 59 MB main process |
| …plus WebKit helper processes | (inside the 369 MB) | ≈ +83 MB (system WebKit; delta measured, noisy) → ≈ 142 MB total |
| Start → first renderer→backend call | 0.53 s | 0.43 s |

Takeaways: a ~40× smaller runtime and roughly 2.5× less memory. Startup is only modestly faster (this app is
tiny, so Electron's startup was already acceptable). A packaged 13rew-Electron DMG was not built, so no
installer-to-installer ratio is claimed.

## Outstanding — needs a human or GitHub

1. 🟡 **Visual / interaction check of the UI.** Screen capture was unavailable in the build environment, so I could not
   look at the window. Please verify: traffic-light position with the Overlay title bar, window dragging, theme
   switching, that **inline `onclick` handlers work under the CSP**, copy/paste (Cmd+C/V), the About card, and the tray menu.
2. 🟡 **Updater end-to-end** on installed packages — procedure and 9 scenarios in `updater-e2e.md`. Today only the
   pieces are verified (config invariants, manifest verification, signed artifact generated, UI state machine). In a
   release build with no published release, the background check failed *silently* (logged only) as designed.
3. 🟡 **Run the workflows on GitHub** (push a branch, open a PR, push a test tag).
   **Important:** your global `~/.gitignore` ignores `.github`, so the new workflows are untracked until you
   run `git add -f .github` (or fix the global ignore).
4. ⛔ **GitHub configuration:** branch protection for `main`/`develop`, the `production` environment with reviewers,
   and secrets. **`TAURI_SIGNING_PRIVATE_KEY`** — a key pair was generated at `~/.tauri/13rew.key` (password-less)
   with the public key already in `tauri.conf.json`. Add the private key to the repo secrets and back it up; if you
   prefer a password or a different key, regenerate and replace `pubkey`.
5. ⛔ **Apple signing & notarization** — wired in `release.yml` but inactive without the `APPLE_*` secrets. Unsigned
   builds show a Gatekeeper warning.
6. ⛔ **Bridge release v1.0.3 on Electron** (from `main`) so existing Electron installs can find the new installer.
7. ⛔ **Windows/Linux** intentionally dropped (no Homebrew there) — a deviation from the original spec.
8. ⛔ **`develop` branch** not created. **Frontend ESLint** not added (no linter existed; CI does a syntax check).
9. Follow-up: remove inline `onclick` handlers so the CSP can drop `'unsafe-inline'` for scripts.

## Breaking / behavioural changes

- Existing Electron installs **cannot auto-update** to Tauri (different feed, signature scheme). Reinstall once; settings carry over.
- macOS only. Minimum macOS 12.
- `brewPath` must be an absolute path to a file named `brew`; `brew_execute` is limited to a fixed set of subcommands.
- Package names containing characters outside `[A-Za-z0-9@+._/-]` are rejected.
- `menubar:disable` now really removes the tray (it was a no-op before).
- The old `window.require('electron')` clipboard fallback and the duplicate native update notifications were removed.
- Release-build update checks are on by default (`appUpdateCheck`), separate from the existing "auto-update brew" setting.
