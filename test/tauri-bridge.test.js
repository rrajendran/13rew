// Tests for the Tauri bridge shim (src/renderer/js/tauri-bridge.js) against a
// mocked Tauri runtime. Run with: node --test test/
const test = require('node:test');
const assert = require('node:assert/strict');
const { createBridge, normalizeError } = require('../src/renderer/js/tauri-bridge.js');

function setup({ invokeImpl } = {}) {
  const calls = [];
  const listeners = new Map(); // event -> Set<callback>
  const invoke = async (cmd, args) => {
    calls.push([cmd, args]);
    if (invokeImpl) return invokeImpl(cmd, args);
    return { ok: true };
  };
  const listen = async (event, cb) => {
    if (!listeners.has(event)) listeners.set(event, new Set());
    listeners.get(event).add(cb);
    return () => listeners.get(event).delete(cb);
  };
  const emit = (event, payload) => (listeners.get(event) || []).forEach((cb) => cb({ payload }));
  return { bridge: createBridge({ invoke, listen }), calls, listeners, emit };
}

test('brewAPI methods map to the expected commands and argument names', async () => {
  const { bridge, calls } = setup();
  const { brewAPI, brewV2 } = bridge;
  await brewAPI.execute('link', ['--overwrite', 'node']);
  await brewAPI.getInfo();
  await brewAPI.getInstalled('cask');
  await brewAPI.getOutdated();
  await brewAPI.search('wget');
  await brewAPI.getPackageInfo('wget');
  await brewAPI.install('firefox', true);
  await brewAPI.uninstall('wget');
  await brewAPI.upgrade();
  await brewAPI.upgrade('node');
  await brewAPI.update();
  await brewAPI.getLogs();
  await brewAPI.getLeaves();
  await brewAPI.notification.send('t', 'b');
  await brewAPI.appUpdate.check();
  await brewAPI.appUpdate.install();
  await brewV2.services.list();
  await brewV2.services.action('start', 'redis');
  await brewV2.deps.tree('node');
  await brewV2.deps.graph(['a', 'b']);
  await brewV2.brewfile.export();
  await brewV2.brewfile.import('brew "a"', { dryRun: false });
  await brewV2.menubar.enable();
  await brewV2.menubar.disable();

  assert.deepEqual(calls, [
    ['brew_execute', { command: 'link', args: ['--overwrite', 'node'] }],
    ['brew_info', undefined],
    ['brew_installed', { kind: 'cask' }],
    ['brew_outdated', undefined],
    ['brew_search', { query: 'wget' }],
    ['brew_package_info', { name: 'wget' }],
    ['brew_install', { name: 'firefox', isCask: true }],
    ['brew_uninstall', { name: 'wget' }],
    ['brew_upgrade', { name: null }],
    ['brew_upgrade', { name: 'node' }],
    ['brew_update', undefined],
    ['brew_logs', undefined],
    ['brew_leaves', undefined],
    ['notification_send', { title: 't', body: 'b' }],
    ['update_check', undefined],
    ['update_install', undefined],
    ['brew_services_list', undefined],
    ['brew_services_action', { action: 'start', name: 'redis' }],
    ['brew_deps_tree', { formula: 'node' }],
    ['brew_deps_graph', { packages: ['a', 'b'] }],
    ['brewfile_export', undefined],
    ['brewfile_import', { content: 'brew "a"', opts: { dryRun: false } }],
    ['menubar_enable', undefined],
    ['menubar_disable', undefined],
  ]);
});

test('exposes the same surface as the Electron preload', () => {
  const { brewAPI, brewV2 } = setup().bridge;
  const keys = (o) => Object.keys(o).sort();
  assert.deepEqual(keys(brewAPI).filter((k) => k !== 'appInfo'), [
    'appUpdate', 'execute', 'getInfo', 'getInstalled', 'getLeaves', 'getLogs', 'getOutdated',
    'getPackageInfo', 'install', 'notification', 'onProgress', 'onUpgradeCurrent',
    'onUpgradeProgress', 'search', 'settings', 'uninstall', 'untap', 'update', 'upgrade',
  ]);
  assert.deepEqual(keys(brewAPI.settings), ['get', 'getAll', 'set']);
  assert.deepEqual(keys(brewAPI.appUpdate), [
    'check', 'install', 'onAvailable', 'onChecking', 'onDownloadProgress', 'onDownloaded',
    'onError', 'onNotAvailable',
  ]);
  assert.deepEqual(keys(brewV2), ['brewfile', 'deps', 'menubar', 'services']);
});

test('settings.get maps null to undefined like electron-store', async () => {
  const { bridge } = setup({ invokeImpl: (cmd) => (cmd === 'settings_get' ? null : true) });
  assert.equal(await bridge.brewAPI.settings.get('missing'), undefined);
});

test('listeners receive event payloads and unsubscribe works', async () => {
  const { bridge, emit, listeners } = setup();
  const seen = [];
  const off = bridge.brewAPI.onProgress((p) => seen.push(p));
  await new Promise((r) => setImmediate(r)); // let async listen() settle
  emit('brew:progress', 'line 1');
  assert.deepEqual(seen, ['line 1']);
  off();
  emit('brew:progress', 'line 2');
  assert.deepEqual(seen, ['line 1']);
  assert.equal(listeners.get('brew:progress').size, 0);
});

test('unsubscribing before listen() resolves still removes the listener', async () => {
  const { bridge, listeners } = setup();
  const off = bridge.brewAPI.appUpdate.onAvailable(() => {});
  off(); // synchronously, before the async listen promise resolves
  await new Promise((r) => setImmediate(r));
  assert.equal(listeners.get('update:available').size, 0);
});

test('all event channels use the original event names', async () => {
  const { bridge, listeners } = setup();
  const { brewAPI } = bridge;
  brewAPI.onProgress(() => {});
  brewAPI.onUpgradeProgress(() => {});
  brewAPI.onUpgradeCurrent(() => {});
  brewAPI.appUpdate.onChecking(() => {});
  brewAPI.appUpdate.onAvailable(() => {});
  brewAPI.appUpdate.onNotAvailable(() => {});
  brewAPI.appUpdate.onDownloaded(() => {});
  brewAPI.appUpdate.onError(() => {});
  brewAPI.appUpdate.onDownloadProgress(() => {});
  await new Promise((r) => setImmediate(r));
  assert.deepEqual([...listeners.keys()].sort(), [
    'brew:progress', 'brew:upgrade:current', 'brew:upgrade:progress', 'update:available',
    'update:checking', 'update:download-progress', 'update:downloaded', 'update:error',
    'update:not-available',
  ]);
});

test('brew failures reject with the structured object (renderer reads .error)', async () => {
  const failure = { success: false, output: 'o', error: 'boom', code: 1 };
  const { bridge } = setup({ invokeImpl: () => Promise.reject(failure) });
  await assert.rejects(bridge.brewAPI.install('x'), (e) => e === failure && e.error === 'boom');
});

test('string errors become Error objects with message and error', async () => {
  const { bridge } = setup({ invokeImpl: () => Promise.reject('Invalid settings key') });
  await assert.rejects(bridge.brewAPI.settings.set('a.b', 1), (e) => {
    assert.ok(e instanceof Error);
    assert.equal(e.message, 'Invalid settings key');
    assert.equal(e.error, 'Invalid settings key');
    assert.equal(e.success, false);
    return true;
  });
  assert.equal(normalizeError({ error: 'x' }).error, 'x');
});

test('openExternal stringifies the url and calls open_external', async () => {
  const { bridge, calls } = setup();
  await bridge.openExternal('https://example.com');
  assert.deepEqual(calls, [['open_external', { url: 'https://example.com' }]]);
});
