/*
 * CSP-safe replacement for inline event-handler attributes.
 *
 * The app's CSP does not reliably allow inline `onclick="fn('x')"` handlers in
 * the Tauri webview, so those buttons silently did nothing. Rather than eval the
 * attribute text, this shim listens once on the document and *parses* the
 * attribute as `path.to.fn(arg, ...)` where each arg is a string/number/boolean/
 * null literal, `this`, `this.value` or `event`. Nothing is evaluated.
 *
 * Loaded as a classic script in the app, and `require`d by the node:test suite.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else api.install(root);
})(typeof window !== 'undefined' ? window : globalThis, function () {
  'use strict';

  const CALL = /^\s*([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)\s*\(([\s\S]*)\)\s*;?\s*$/;

  /** Split an argument list on top-level commas (ignoring commas inside strings). */
  function splitArgs(src) {
    const out = [];
    let cur = '';
    let quote = null;
    for (let i = 0; i < src.length; i++) {
      const c = src[i];
      if (quote) {
        cur += c;
        if (c === '\\') cur += src[++i] ?? '';
        else if (c === quote) quote = null;
      } else if (c === '"' || c === "'") {
        quote = c;
        cur += c;
      } else if (c === ',') {
        out.push(cur);
        cur = '';
      } else {
        cur += c;
      }
    }
    if (quote) throw new Error('unterminated string');
    if (cur.trim() !== '' || out.length) out.push(cur);
    return out;
  }

  function unquote(tok) {
    const q = tok[0];
    let out = '';
    for (let i = 1; i < tok.length - 1; i++) {
      const c = tok[i];
      if (c !== '\\') { out += c; continue; }
      const n = tok[++i];
      out += n === 'n' ? '\n' : n === 't' ? '\t' : n === 'r' ? '\r' : n;
    }
    return q ? out : tok;
  }

  function parseArg(raw, el, event) {
    const t = raw.trim();
    if (/^(['"])[\s\S]*\1$/.test(t)) return unquote(t);
    if (/^-?\d+(\.\d+)?$/.test(t)) return Number(t);
    if (t === 'true') return true;
    if (t === 'false') return false;
    if (t === 'null') return null;
    if (t === 'undefined') return undefined;
    if (t === 'this') return el;
    if (t === 'this.value') return el.value;
    if (t === 'event') return event;
    throw new Error(`unsupported argument: ${t}`);
  }

  /** Resolve "a.b.fn" against root; returns [fn, thisArg]. */
  function resolve(root, path) {
    const parts = path.split('.');
    let owner = root;
    for (let i = 0; i < parts.length - 1; i++) owner = owner?.[parts[i]];
    const fn = owner?.[parts[parts.length - 1]];
    return typeof fn === 'function' ? [fn, owner] : [null, null];
  }

  function run(root, code, el, event) {
    const m = CALL.exec(code || '');
    if (!m) { console.error('[13rew] unsupported inline handler:', code); return; }
    try {
      const [fn, owner] = resolve(root, m[1]);
      if (!fn) { console.error('[13rew] inline handler not found:', m[1]); return; }
      const args = splitArgs(m[2]).map((a) => parseArg(a, el, event));
      const result = fn.apply(owner, args);
      if (result && typeof result.catch === 'function') {
        result.catch((e) => console.error(`[13rew] ${m[1]} failed`, e));
      }
    } catch (e) {
      console.error('[13rew] inline handler error:', code, e);
    }
  }

  function install(win) {
    const doc = win.document;
    for (const type of ['click', 'input', 'keydown']) {
      const attr = 'on' + type;
      doc.addEventListener(type, (event) => {
        const el = event.target && event.target.closest ? event.target.closest(`[${attr}]`) : null;
        if (el) run(win, el.getAttribute(attr), el, event);
      });
    }
  }

  return { install, run, splitArgs, parseArg };
});
