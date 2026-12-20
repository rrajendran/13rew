/*
 * Application update UI (About card in Settings).
 *
 * Subscribes once at startup to the backend `update:*` events and keeps the
 * state, so progress survives navigating away from Settings. The panel is
 * rendered into `#update-panel` whenever the Settings view is shown.
 *
 * Flow: check -> available (release notes) -> downloading (progress, signature
 * verified by the backend) -> ready -> Install & Restart. Never forced: the
 * user decides when to restart. Errors offer Retry.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.updateUI = api;
})(typeof window !== 'undefined' ? window : globalThis, function () {
  'use strict';

  const state = {
    status: 'idle', // idle | checking | downloading | ready | installing | uptodate | error
    currentVersion: null,
    latestVersion: null,
    notes: null,
    percent: 0,
    error: null,
    lastChecked: null,
    devBuild: false,
  };
  let initialised = false;

  const esc = (s) =>
    String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  /** Pure state transition for a backend event (exported for tests). */
  function reduce(s, event, data = {}) {
    const next = { ...s };
    switch (event) {
      case 'checking':
        next.status = 'checking';
        next.error = null;
        break;
      case 'available':
        next.status = 'downloading';
        next.latestVersion = data.version ?? null;
        next.currentVersion = data.currentVersion ?? s.currentVersion;
        next.notes = data.notes ?? null;
        next.percent = 0;
        next.error = null;
        break;
      case 'progress':
        next.status = 'downloading';
        next.percent = Math.max(0, Math.min(100, Number(data.percent) || 0));
        break;
      case 'downloaded':
        next.status = 'ready';
        next.latestVersion = data.version ?? s.latestVersion;
        next.percent = 100;
        break;
      case 'not-available':
        next.status = 'uptodate';
        next.currentVersion = data.version ?? s.currentVersion;
        next.latestVersion = null;
        next.notes = null;
        next.lastChecked = Date.now();
        next.devBuild = data.devBuild === true;
        break;
      case 'error':
        next.status = 'error';
        next.error = data.message || 'Failed to check for updates';
        break;
      case 'installing':
        next.status = 'installing';
        break;
      default:
        break;
    }
    return next;
  }

  function statusHtml(s) {
    const muted = 'color: var(--text-muted); font-size: 13px;';
    switch (s.status) {
      case 'checking':
        return `<div style="${muted}">Checking for updates…</div>`;
      case 'downloading':
        return `
          <div style="color: var(--text-primary); font-size: 14px; margin-bottom: 6px;">
            Version ${esc(s.latestVersion)} is available — downloading… ${esc(s.percent)}%
          </div>
          <div style="height:6px; background: var(--border-color); border-radius:3px; overflow:hidden; max-width:360px;"
               role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${esc(s.percent)}">
            <div style="height:100%; width:${esc(s.percent)}%; background: var(--accent-color, #58a6ff); transition: width .2s;"></div>
          </div>`;
      case 'ready':
        return `<div style="color: var(--text-primary); font-size: 14px;">Version ${esc(s.latestVersion)} is downloaded and verified. Restart 13rew to finish updating.</div>`;
      case 'installing':
        return `<div style="${muted}">Installing update — 13rew will restart…</div>`;
      case 'uptodate':
        if (s.devBuild) return `<div style="${muted}">Update checks are disabled in development builds (v${esc(s.currentVersion)}). Install a release build to test updates.</div>`;
        return `<div style="color: var(--text-primary); font-size: 14px;">✓ You're up to date${s.currentVersion ? ` (v${esc(s.currentVersion)})` : ''}.</div>`;
      case 'error':
        return `<div style="color: var(--error-color, #f85149); font-size: 14px;">Update failed: ${esc(s.error)}</div>`;
      default:
        return `<div style="${muted}">Update status: idle</div>`;
    }
  }

  function notesHtml(s) {
    if (!s.notes || !['downloading', 'ready'].includes(s.status)) return '';
    return `
      <details style="margin-top:10px;" open>
        <summary style="cursor:pointer; color: var(--text-muted); font-size:13px;">Release notes</summary>
        <pre style="white-space:pre-wrap; font-size:12px; color: var(--text-muted); margin-top:6px; max-height:160px; overflow:auto;">${esc(s.notes)}</pre>
      </details>`;
  }

  function panelHtml(s) {
    const busy = ['checking', 'downloading', 'installing'].includes(s.status);
    const checkLabel = s.status === 'error' ? 'Retry' : 'Check for Updates';
    return `
      <div aria-live="polite">${statusHtml(s)}</div>
      ${notesHtml(s)}
      <div style="margin-top: 12px; display:flex; gap:10px; flex-wrap:wrap;">
        <button class="btn btn-secondary" id="check-updates-btn" ${busy || s.status === 'ready' ? 'disabled' : ''}>${checkLabel}</button>
        ${s.status === 'ready' ? '<button class="btn btn-primary" id="install-update-btn">Install &amp; Restart</button>' : ''}
      </div>`;
  }

  function render() {
    const el = typeof document !== 'undefined' ? document.getElementById('update-panel') : null;
    if (!el) return;
    el.innerHTML = panelHtml(state);
    const check = document.getElementById('check-updates-btn');
    if (check) check.addEventListener('click', checkNow);
    const install = document.getElementById('install-update-btn');
    if (install) install.addEventListener('click', installNow);
  }

  function apply(event, data) {
    Object.assign(state, reduce(state, event, data));
    render();
  }

  async function checkNow() {
    apply('checking');
    try {
      await window.brewAPI.appUpdate.check(); // result arrives via events
    } catch (e) {
      apply('error', { message: (e && (e.error || e.message)) || String(e) });
    }
  }

  async function installNow() {
    apply('installing');
    try {
      const res = await window.brewAPI.appUpdate.install(); // only returns on failure
      if (res && res.success === false) apply('error', { message: res.error });
    } catch (e) {
      apply('error', { message: (e && (e.error || e.message)) || String(e) });
    }
  }

  /** Subscribe to backend events once, at app startup. */
  function init() {
    if (initialised || typeof window === 'undefined' || !window.brewAPI) return;
    initialised = true;
    const u = window.brewAPI.appUpdate;
    u.onChecking(() => apply('checking'));
    u.onAvailable((d) => apply('available', d));
    u.onDownloadProgress((d) => apply('progress', d));
    u.onDownloaded((d) => apply('downloaded', d));
    u.onNotAvailable((d) => apply('not-available', d));
    u.onError((d) => apply('error', d));
    if (window.brewAPI.appInfo) {
      window.brewAPI.appInfo().then((i) => { state.currentVersion = i.version; render(); }).catch(() => {});
    }
  }

  /** Called by the Settings view after its HTML is in the DOM. */
  function mount() {
    render();
  }

  return { init, mount, reduce, panelHtml, getState: () => ({ ...state }), checkNow, installNow };
});
