const test = require('node:test');
const assert = require('node:assert/strict');
const { reduce, panelHtml } = require('../src/renderer/js/update-ui.js');

const base = {
  status: 'idle', currentVersion: '1.0.0', latestVersion: null, notes: null,
  percent: 0, error: null, lastChecked: null,
};

test('happy path: check -> available -> progress -> downloaded', () => {
  let s = reduce(base, 'checking');
  assert.equal(s.status, 'checking');
  s = reduce(s, 'available', { version: '1.0.1', currentVersion: '1.0.0', notes: 'Fixes' });
  assert.deepEqual([s.status, s.latestVersion, s.notes, s.percent], ['downloading', '1.0.1', 'Fixes', 0]);
  s = reduce(s, 'progress', { percent: 42 });
  assert.equal(s.percent, 42);
  s = reduce(s, 'downloaded', { version: '1.0.1' });
  assert.deepEqual([s.status, s.percent], ['ready', 100]);
});

test('up to date records the version and clears release info', () => {
  const s = reduce({ ...base, latestVersion: '9', notes: 'x' }, 'not-available', { version: '1.0.1' });
  assert.equal(s.status, 'uptodate');
  assert.equal(s.currentVersion, '1.0.1');
  assert.equal(s.latestVersion, null);
  assert.equal(s.notes, null);
  assert.ok(s.lastChecked);
});

test('errors are surfaced and a new check clears them (retry)', () => {
  let s = reduce(base, 'error', { message: 'network down' });
  assert.deepEqual([s.status, s.error], ['error', 'network down']);
  assert.match(panelHtml(s), /network down/);
  assert.match(panelHtml(s), />Retry</);
  s = reduce(s, 'checking');
  assert.deepEqual([s.status, s.error], ['checking', null]);
  assert.equal(reduce(base, 'error', {}).error, 'Failed to check for updates');
});

test('progress is clamped to 0..100', () => {
  assert.equal(reduce(base, 'progress', { percent: 250 }).percent, 100);
  assert.equal(reduce(base, 'progress', { percent: -5 }).percent, 0);
  assert.equal(reduce(base, 'progress', { percent: 'abc' }).percent, 0);
});

test('install button only appears once an update is ready; check disabled while busy', () => {
  assert.doesNotMatch(panelHtml({ ...base, status: 'downloading', latestVersion: '2', percent: 10 }), /install-update-btn/);
  const ready = panelHtml({ ...base, status: 'ready', latestVersion: '2' });
  assert.match(ready, /install-update-btn/);
  assert.match(panelHtml({ ...base, status: 'checking' }), /id="check-updates-btn" disabled/);
  assert.match(panelHtml({ ...base, status: 'uptodate' }), /You're up to date \(v1\.0\.0\)/);
});

test('release notes and versions are HTML-escaped', () => {
  const html = panelHtml({
    ...base, status: 'downloading', latestVersion: '<b>2</b>', notes: '<img src=x onerror=alert(1)>', percent: 5,
  });
  assert.doesNotMatch(html, /<img src=x/);
  assert.match(html, /&lt;img src=x onerror=alert\(1\)&gt;/);
  assert.match(html, /&lt;b&gt;2&lt;\/b&gt;/);
});

test('dev builds say checks are disabled instead of "up to date"', () => {
  const s = reduce({ ...base }, 'not-available', { version: '1.0.2', devBuild: true });
  assert.equal(s.devBuild, true);
  assert.match(panelHtml(s), /disabled in development builds/);
  assert.doesNotMatch(panelHtml(s), /You're up to date/);
  assert.equal(reduce(s, 'not-available', { version: '1.0.2' }).devBuild, false);
});
