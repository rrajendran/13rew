// Guards that keep release/IPC configuration from silently drifting.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
const read = (p) => fs.readFileSync(path.join(root, p), 'utf8');

test('every command is registered, listed in build.rs and granted in the capability', () => {
  const buildRs = read('src-tauri/build.rs');
  const listed = [...buildRs.split('fn main')[0].matchAll(/"([a-z_]+)",/g)].map((m) => m[1]).sort();

  const handler = read('src-tauri/src/lib.rs').match(/generate_handler!\[([\s\S]*?)\]/)[1];
  const registered = [...handler.matchAll(/commands::\w+::(\w+)/g)].map((m) => m[1]).sort();

  const cap = JSON.parse(read('src-tauri/capabilities/default.json'));
  const granted = cap.permissions
    .filter((p) => p.startsWith('allow-'))
    .map((p) => p.slice('allow-'.length).replace(/-/g, '_'))
    .sort();

  assert.deepEqual(registered, listed, 'lib.rs handlers vs build.rs COMMANDS');
  assert.deepEqual(granted, listed, 'capabilities/default.json vs build.rs COMMANDS');
});

test('capability is least-privilege: no fs/shell/plugin permissions', () => {
  const cap = JSON.parse(read('src-tauri/capabilities/default.json'));
  for (const p of cap.permissions) {
    assert.doesNotMatch(p, /^(fs|shell|http|opener|dialog):/, `unexpected permission ${p}`);
  }
  assert.deepEqual(cap.windows, ['main']);
});

test('bridge calls only commands that exist', () => {
  const bridge = read('src/renderer/js/tauri-bridge.js');
  const called = new Set([...bridge.matchAll(/call\('([a-z_]+)'/g)].map((m) => m[1]));
  const exposed = new Set([...read('src-tauri/build.rs').split('fn main')[0].matchAll(/"([a-z_]+)",/g)].map((m) => m[1]));
  for (const c of called) assert.ok(exposed.has(c), `bridge calls unknown command ${c}`);
});

test('updater config: public key present, https endpoint, no private key committed', () => {
  const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
  const u = conf.plugins.updater;
  assert.ok(u.pubkey && u.pubkey.length > 40, 'pubkey missing');
  assert.ok(u.endpoints.length > 0 && u.endpoints.every((e) => e.startsWith('https://')), 'endpoints must be https');
  assert.equal(conf.bundle.createUpdaterArtifacts, true);
  assert.notEqual(u.dangerousInsecureTransportProtocol, true);
  assert.equal(conf.identifier, 'com.brewdesktop.app', 'app identifier must stay stable for update/data continuity');
});

test('versions are consistent across package.json, Cargo and tauri.conf.json', async () => {
  const { collectVersions, check } = await import('../scripts/check-version.mjs');
  assert.deepEqual(check(collectVersions()), []);
  assert.ok(check(collectVersions(), 'v0.0.0-nope').length > 0);
});

test('check() flags mismatches and bad tags', async () => {
  const { check } = await import('../scripts/check-version.mjs');
  const same = { a: '1.2.3', b: '1.2.3' };
  assert.deepEqual(check(same, 'v1.2.3'), []);
  assert.match(check(same, 'v1.2.4')[0], /does not match/);
  assert.match(check({ a: '1.2.3', b: '1.2.4' })[0], /differ/);
  assert.match(check({ a: 'x' })[0], /not a valid semantic version/);
  assert.match(check(same, 'release-1')[0], /must look like/);
});

test('no private signing keys in files that git would commit', () => {
  const { execFileSync } = require('node:child_process');
  // Tracked + untracked-but-not-ignored files; symlinks/missing files are skipped.
  const files = execFileSync('git', ['ls-files', '-co', '--exclude-standard', '-z'], { cwd: root })
    .toString().split('\0').filter(Boolean);
  const marker = 'untrusted comment: minisign encrypted' + ' secret key';
  const bad = [];
  for (const f of files) {
    const p = path.join(root, f);
    let st;
    try { st = fs.lstatSync(p); } catch { continue; }
    if (!st.isFile()) continue;
    if (/\.key$/.test(f)) bad.push(f);
    else if (st.size < 8192 && fs.readFileSync(p, 'utf8').includes(marker)) bad.push(f);
  }
  assert.deepEqual(bad, []);
});

test('inline handlers keep working: Tauri must not inject a nonce/hash into script-src', () => {
  const sec = JSON.parse(read('src-tauri/tauri.conf.json')).app.security;
  const inline = /\son(click|change|input|submit|keydown)=/.test(read('src/renderer/js/views.js'));
  if (inline && /script-src[^;]*'unsafe-inline'/.test(sec.csp)) {
    // A nonce/hash in script-src makes browsers ignore 'unsafe-inline', silently killing every onclick.
    assert.ok((sec.dangerousDisableAssetCspModification || []).includes('script-src'));
  }
});
