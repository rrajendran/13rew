const test = require('node:test');
const assert = require('node:assert/strict');

const tag = 'v1.2.3';
const asset = (name) => ({ name });
const good = () => ({
  tag,
  release: {
    isDraft: true,
    assets: ['13rew_1.2.3_universal.dmg', '13rew_universal.app.tar.gz', '13rew_universal.app.tar.gz.sig', 'latest.json'].map(asset),
  },
  manifest: {
    version: '1.2.3',
    pub_date: '2026-11-05T10:00:00Z',
    notes: 'x',
    platforms: {
      'darwin-aarch64': { signature: 'SIG', url: `https://github.com/o/r/releases/download/${tag}/13rew_universal.app.tar.gz` },
      'darwin-x86_64': { signature: 'SIG', url: `https://github.com/o/r/releases/download/${tag}/13rew_universal.app.tar.gz` },
    },
  },
  sigs: { '13rew_universal.app.tar.gz': 'SIG\n' },
});

test('a complete, consistent draft passes', async () => {
  const { verify } = await import('../scripts/verify-release.mjs');
  assert.deepEqual(verify(good()), []);
});

test('rejects each class of bad release', async () => {
  const { verify } = await import('../scripts/verify-release.mjs');
  const cases = [
    ['already published', (r) => { r.release.isDraft = false; }, /not a draft/],
    ['no dmg', (r) => { r.release.assets = r.release.assets.filter((a) => !a.name.endsWith('.dmg')); }, /\.dmg/],
    ['no manifest asset', (r) => { r.release.assets = r.release.assets.filter((a) => a.name !== 'latest.json'); }, /latest\.json was not uploaded/],
    ['wrong version', (r) => { r.manifest.version = '1.2.2'; }, /!= tag version/],
    ['missing platform', (r) => { delete r.manifest.platforms['darwin-x86_64']; }, /darwin-x86_64/],
    ['empty signature', (r) => { r.manifest.platforms['darwin-aarch64'].signature = ''; }, /unsigned/],
    ['http url', (r) => { r.manifest.platforms['darwin-aarch64'].url = 'http://example.com/a.tar.gz'; }, /https/],
    ['url to missing asset', (r) => { r.manifest.platforms['darwin-aarch64'].url = `https://x/releases/download/${tag}/ghost.tar.gz`; }, /not a release asset/],
    ['url for another release', (r) => { r.manifest.platforms['darwin-aarch64'].url = 'https://x/releases/download/v0.0.1/13rew_universal.app.tar.gz'; }, /does not reference release/],
    ['sig mismatch', (r) => { r.sigs['13rew_universal.app.tar.gz'] = 'OTHER'; }, /differs/],
    ['bad date', (r) => { r.manifest.pub_date = 'nope'; }, /pub_date/],
  ];
  for (const [name, mutate, expected] of cases) {
    const r = good();
    mutate(r);
    const problems = verify(r);
    assert.ok(problems.some((p) => expected.test(p)), `${name}: expected ${expected}, got ${JSON.stringify(problems)}`);
  }
  assert.ok(verify({ ...good(), manifest: null }).some((p) => /missing or unreadable/.test(p)));
});
