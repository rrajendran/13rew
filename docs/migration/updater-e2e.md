# Updater end-to-end test (local, on real installed packages)

Goal (migration spec §15.8): prove an *installed* v1.0.0 detects, downloads, verifies and installs v1.0.1,
relaunches into 1.0.1, keeps user data, and rejects bad signatures — without touching GitHub.

The shipped config only allows https endpoints, so the test uses **throwaway builds** configured via
`--config` overrides. Production config is never modified.

## 1. Test key pair (never your release key)

```bash
npx tauri signer generate --ci -w /tmp/e2e.key -p ""      # prints the public key path
export TAURI_SIGNING_PRIVATE_KEY="$(cat /tmp/e2e.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
PUB=$(cat /tmp/e2e.key.pub)
```

## 2. Build 1.0.0 and 1.0.1 pointing at a local server

```bash
CFG='{"plugins":{"updater":{"pubkey":"'"$PUB"'","endpoints":["http://127.0.0.1:8765/latest.json"],"dangerousInsecureTransportProtocol":true}}}'

node scripts/set-version.mjs 1.0.1 && npx tauri build --bundles app --config "$CFG"
mkdir -p /tmp/e2e/serve && cp src-tauri/target/release/bundle/macos/13rew.app.tar.gz* /tmp/e2e/serve/

node scripts/set-version.mjs 1.0.0 && npx tauri build --bundles app --config "$CFG"
rm -rf /tmp/e2e/13rew.app && cp -R src-tauri/target/release/bundle/macos/13rew.app /tmp/e2e/    # the "installed" app
```

Release builds only (`debug_assertions` off) — debug builds skip update checks by design.

## 3. Manifest + server

```bash
cat > /tmp/e2e/serve/latest.json <<EOF
{ "version": "1.0.1", "notes": "e2e", "pub_date": "2026-01-01T00:00:00Z",
  "platforms": { "darwin-aarch64": { "signature": "$(cat /tmp/e2e/serve/13rew.app.tar.gz.sig)",
                                     "url": "http://127.0.0.1:8765/13rew.app.tar.gz" } } }
EOF
(cd /tmp/e2e/serve && python3 -m http.server 8765 --bind 127.0.0.1) &
```
(use `darwin-x86_64` on Intel.)

## 4. Scenarios

| # | Scenario | How | Expected |
|---|---|---|---|
| 1 | Detect + download + verify | Launch `/tmp/e2e/13rew.app` with `REW13_DATA_DIR` unset → Settings → About → *Check for Updates* | "Version 1.0.1 is available", progress, "downloaded and verified" |
| 2 | Install + restart | *Install & Restart* | App relaunches; About shows `v1.0.1` |
| 3 | Data preserved | Set a theme and note `~/Library/Application Support/13rew/config.json` checksum of non-update keys before/after | Unchanged |
| 4 | Up to date | *Check for Updates* on 1.0.1 | "You're up to date (v1.0.1)" |
| 5 | Bad signature | Replace `signature` in `latest.json` with another bundle's `.sig`, relaunch 1.0.0 | Error shown, **app not replaced** |
| 6 | Tampered artifact | Append a byte to `13rew.app.tar.gz` | Error (signature mismatch), not installed |
| 7 | Endpoint down | Stop the server | Manual check: error + *Retry*; background check: silent |
| 8 | Wrong platform | Remove the `darwin-*` entry for this arch | No update offered |
| 9 | Interrupted download | Kill the server mid-download | Error + *Retry*; old app intact |

## 5. Clean up

```bash
node scripts/set-version.mjs 1.0.2      # restore the real version
git status --short                       # confirm only intended files changed
rm -rf /tmp/e2e /tmp/e2e.key*
```

## Status

Not yet executed in this repository — scenarios 1–9 are **pending manual validation**. What is
automatically verified today: updater config invariants (`test/repo-consistency.test.js`), release/manifest
validation (`test/verify-release.test.js`), the update UI state machine (`test/update-ui.test.js`),
and that a signed `.app.tar.gz` + `.sig` is produced by the build.
