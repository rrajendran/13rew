# Releasing 13rew

Releases are built, signed and published by GitHub Actions when a version tag is pushed.
Installed apps update themselves from the published `latest.json` using the Tauri updater.

> **Scope:** macOS only (Apple Silicon + Intel, shipped as one universal app). Homebrew is the
> product, so Windows/Linux builds are intentionally not produced.

## TL;DR

```bash
git checkout main && git pull
./release.sh patch          # or minor | major | 1.2.3 — bumps all versions, tests, commits, tags
git push origin main && git push origin v1.2.3
```

GitHub Actions (`release.yml`) then: validates the tag → tests → builds & signs → creates a **draft**
release → verifies every asset and `latest.json` → publishes. Existing users get the update in-app.

## Single source of truth for the version

The version lives in four files that must always match; `scripts/check-version.mjs` enforces it
(in CI, in `release.sh`, and against the tag in `release.yml`):

| File | Field |
|---|---|
| `package.json` | `version` |
| `src-tauri/Cargo.toml` | `[package] version` |
| `src-tauri/Cargo.lock` | `rew13` entry (refreshed by cargo) |
| `src-tauri/tauri.conf.json` | `version` |

Use `node scripts/set-version.mjs <x.y.z|patch|minor|major>` — never edit them by hand.
`release.sh` refuses to reuse a tag that exists locally or on `origin`; published releases are immutable.

## Branching & commits

| Branch | Purpose |
|---|---|
| `main` | Production-ready; **tags are only valid on `main`** (release workflow enforces it) |
| `develop` | Integration |
| `feature/*`, `bugfix/*` | Work branches → PR into `develop` |
| `release/*` | Release preparation (`release-draft.yml` opens one) |
| `hotfix/*` | Urgent fix → PR into `main`, then merge back to `develop` |

Conventional commits: `feat:`, `fix:`, `refactor:`, `build:`, `ci:`, `docs:`, `chore:`, `test:`.
Label PRs (`feature`, `bug`, `breaking-change`, `security`, …) — `.github/release.yml` groups the
auto-generated release notes by label.

### Branch protection (must be configured in GitHub; cannot be done from the repo)

Settings → Branches → add rules for `main` and `develop`:
- Require a pull request before merging
- Require status checks: **Frontend lint & tests**, **Rust fmt, clippy & tests**, **Dependency audit**, **Build app (debug, unsigned)**
- Require branches to be up to date; block force-pushes and deletions
- (Optional) Settings → Tags: protect `v*` so only maintainers can create release tags

Settings → Environments → create **`production`** with required reviewers; `release.yml`'s `build`
and `publish` jobs run in it, so a human approves every production release and its secrets are only
exposed to that environment.

## Secrets

Settings → Secrets and variables → Actions (preferably as **environment secrets** on `production`).

| Secret | Required | Purpose |
|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | **Yes** | Signs the updater bundle. The release fails without it. |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | If the key has a password | Unlocks the key |
| `APPLE_CERTIFICATE` | No* | Base64 of the Developer ID Application `.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | With cert | `.p12` password |
| `APPLE_SIGNING_IDENTITY` | With cert | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID` | For notarization | Apple ID email |
| `APPLE_PASSWORD` | For notarization | App-specific password |
| `APPLE_TEAM_ID` | For notarization | Developer Team ID |

\* If `APPLE_CERTIFICATE` is not set the workflow builds an **ad-hoc signed, un-notarized** app. It
installs and updates, but Gatekeeper shows an "unidentified developer" warning on first launch
(right-click → Open). Windows secrets are not needed (no Windows build).

### Updater signing key

The key pair is created once with `npx tauri signer generate -w ~/.tauri/13rew.key`.

- The **public** key is committed in `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`.
- The **private** key never enters the repo (a test fails the build if one is committed). Store it
  in the GitHub secret `TAURI_SIGNING_PRIVATE_KEY` and in a password manager.
- **If the private key is lost, installed apps can never be updated again** — they would only
  accept updates signed by the original key. Users would have to reinstall manually. Back it up.
- To rotate: ship a release signed with the old key that contains the new `pubkey`, then switch.

## What the release workflow checks

1. Tag matches `vMAJOR.MINOR.PATCH` and equals the version in all four files.
2. The tagged commit is an ancestor of `main`.
3. No published release exists for the tag.
4. `npm test` (JS + Rust) and clippy pass.
5. The updater private key secret is present.
6. After building: `scripts/verify-release.mjs` confirms the draft has a `.dmg`, the `.app.tar.gz`
   updater bundle, and a `latest.json` whose version equals the tag, with **non-empty signatures**,
   https URLs that point to real assets of this release, and signatures equal to the `.sig` files.
7. Only then is the draft published and `latest.json` re-fetched from the public URL.

If any step fails, nothing is published and users are not notified.

## Update behaviour

- Checks 5 s after launch and every 6 h (setting: *Check for 13rew updates automatically*,
  key `appUpdateCheck`, default on). Manual: Settings → About → *Check for Updates*.
- Downloads in the background with progress; the signature is verified against the embedded public
  key before anything is installed. Unsigned or mis-signed bundles are rejected.
- Installing is always the user's choice (*Install & Restart*); there are no forced updates.
- User data lives in `~/Library/Application Support/13rew/` (outside the app bundle) and is never
  touched by an update.
- Debug builds (`tauri dev`) never check for updates.

## Recovery if an update fails

Tauri has no automatic rollback; the recovery path is manual and always available:

1. The previous app stays usable if the download or signature check fails (nothing is replaced).
2. If an installed update misbehaves: download the previous version's `.dmg` from
   **GitHub Releases** (all releases are kept; assets are never deleted), drag `13rew.app` to
   `/Applications` replacing the current one. Settings and logs are preserved.
3. To stop a bad release reaching more users: edit the release on GitHub and mark it as a
   *draft* or *pre-release* — `releases/latest` (what `latest.json` is resolved from) then points at
   the previous good release.
4. Publish a fixed version (higher number) — never re-use or overwrite a version.

## Migrating Electron users (one-time)

Electron installs read `latest-mac.yml` (electron-updater) and cannot update directly to a Tauri
build. Ship a final Electron release (v1.0.3, from `main`) whose update notice tells users to
download the new installer; after that the Tauri updater takes over. Settings carry over because
the new app reads the same `config.json`.

## Testing the updater end-to-end locally

See `docs/migration/updater-e2e.md`.
