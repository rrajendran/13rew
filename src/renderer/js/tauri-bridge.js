/*
 * Tauri bridge — replaces the Electron preload (src/main/preload.js).
 *
 * Exposes the same `window.brewAPI` / `window.brewV2` surface the renderer has
 * always used, implemented on top of Tauri commands and events. Keeping this
 * shim means views.js / actions.js / app.js need no Electron-specific changes.
 *
 * Loaded as a classic script in the app, and `require`d by the node:test suite
 * (test/tauri-bridge.test.js) with a mocked Tauri runtime.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) {
    module.exports = api;
  } else {
    api.install(root);
  }
})(typeof window !== 'undefined' ? window : globalThis, function () {
  'use strict';

  /**
   * Tauri rejects with whatever the command returned as its error: an object
   * for brew failures ({success, output, error, code} — kept as is, the
   * renderer reads `.error`) or a plain string for validation errors.
   */
  function normalizeError(err) {
    if (err && typeof err === 'object') return err;
    const message = String(err);
    return Object.assign(new Error(message), { success: false, error: message });
  }

  function createBridge({ invoke, listen }) {
    const call = (cmd, args) => invoke(cmd, args).catch((e) => { throw normalizeError(e); });

    // Subscribe to a backend event; returns a synchronous unsubscribe function
    // (even though Tauri's listen() is async), like the preload wrappers did.
    function on(event, callback) {
      let unlisten = null;
      let cancelled = false;
      Promise.resolve(listen(event, (e) => callback(e.payload))).then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      });
      return () => {
        cancelled = true;
        if (unlisten) { unlisten(); unlisten = null; }
      };
    }

    const brewAPI = {
      // Brew commands
      execute: (command, args) => call('brew_execute', { command, args }),
      getInfo: () => call('brew_info'),
      getInstalled: (type) => call('brew_installed', { kind: type }),
      getOutdated: () => call('brew_outdated'),
      search: (query) => call('brew_search', { query }),
      getPackageInfo: (packageName) => call('brew_package_info', { name: packageName }),
      install: (packageName, isCask) => call('brew_install', { name: packageName, isCask }),
      uninstall: (packageName) => call('brew_uninstall', { name: packageName }),
      upgrade: (packageName) => call('brew_upgrade', { name: packageName ?? null }),
      update: () => call('brew_update'),
      untap: (tapName) => call('brew_untap', { name: tapName }),
      getLogs: () => call('brew_logs'),
      getLeaves: () => call('brew_leaves'),

      // Progress listeners
      onProgress: (cb) => on('brew:progress', cb),
      onUpgradeProgress: (cb) => on('brew:upgrade:progress', cb),
      onUpgradeCurrent: (cb) => on('brew:upgrade:current', cb),

      // Settings
      settings: {
        get: (key) => call('settings_get', { key }).then((v) => (v === null ? undefined : v)),
        set: (key, value) => call('settings_set', { key, value }),
        getAll: () => call('settings_get_all'),
      },

      // Notifications
      notification: {
        send: (title, body) => call('notification_send', { title, body }),
      },

      // App information (About section)
      appInfo: () => call('app_info'),

      // Application updates (Tauri updater plugin, same event names as before)
      appUpdate: {
        check: () => call('update_check'),
        install: () => call('update_install'),
        onChecking: (cb) => on('update:checking', cb),
        onAvailable: (cb) => on('update:available', cb),
        onNotAvailable: (cb) => on('update:not-available', cb),
        onDownloaded: (cb) => on('update:downloaded', cb),
        onError: (cb) => on('update:error', cb),
        onDownloadProgress: (cb) => on('update:download-progress', cb),
      },
    };

    const brewV2 = {
      services: {
        list: () => call('brew_services_list'),
        action: (action, name) => call('brew_services_action', { action, name }),
      },
      deps: {
        tree: (formula) => call('brew_deps_tree', { formula }),
        graph: (packages) => call('brew_deps_graph', { packages }),
      },
      brewfile: {
        export: () => call('brewfile_export'),
        import: (content, opts) => call('brewfile_import', { content, opts }),
      },
      menubar: {
        enable: () => call('menubar_enable'),
        disable: () => call('menubar_disable'),
      },
    };

    const openExternal = (url) => call('open_external', { url: String(url) });

    return { brewAPI, brewV2, openExternal };
  }

  const isWebUrl = (u) => /^https?:\/\//i.test(String(u));

  /** Wire the bridge into a browser window. */
  function install(win) {
    const tauri = win.__TAURI__;
    if (!tauri || !tauri.core || !tauri.event) {
      console.error('[13rew] Tauri runtime not available; backend calls will fail.');
      return null;
    }
    const bridge = createBridge({ invoke: tauri.core.invoke, listen: tauri.event.listen });
    win.brewAPI = bridge.brewAPI;
    win.brewV2 = bridge.brewV2;

    // External links open in the default browser, not inside the app webview.
    const nativeOpen = win.open ? win.open.bind(win) : null;
    win.open = function (url, ...rest) {
      if (isWebUrl(url)) {
        bridge.openExternal(url).catch((e) => console.error('[13rew] open failed', e));
        return null;
      }
      return nativeOpen ? nativeOpen(url, ...rest) : null;
    };
    win.document.addEventListener('click', (e) => {
      const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
      if (a && isWebUrl(a.getAttribute('href'))) {
        e.preventDefault();
        bridge.openExternal(a.getAttribute('href')).catch((err) => console.error('[13rew] open failed', err));
      }
    }, true);
    return bridge;
  }

  return { createBridge, install, normalizeError };
});
