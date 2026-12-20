const test = require('node:test');
const assert = require('node:assert');
const { run, splitArgs } = require('../src/renderer/js/inline-handlers.js');

test('splitArgs keeps commas inside strings', () => {
  assert.deepStrictEqual(splitArgs("'a,b', 2"), ["'a,b'", ' 2']);
  assert.deepStrictEqual(splitArgs(''), []);
});

test('calls handlers with literal, this.value and event args', () => {
  const calls = [];
  const root = {
    handleInstall: (...a) => calls.push(['install', ...a]),
    handleSearch: (v) => calls.push(['search', v]),
    handleKey: (e) => calls.push(['key', e.key]),
    app: { navigateTo(v) { calls.push([this === root.app, v]); } },
  };
  run(root, "handleInstall('wget', true)", {}, null);
  run(root, 'handleSearch(this.value)', { value: 'node' }, null);
  run(root, 'handleKey(event)', {}, { key: 'Enter' });
  run(root, "window.app.navigateTo('install')", {}, null);
  root.window = root;
  run(root, "window.app.navigateTo('install')", {}, null);
  assert.deepStrictEqual(calls.slice(0, 3), [['install', 'wget', true], ['search', 'node'], ['key', 'Enter']]);
  assert.deepStrictEqual(calls[3], [true, 'install']);
});

test('decodes escapes and never evaluates arbitrary code', () => {
  const calls = [];
  const root = { f: (s) => calls.push(s) };
  run(root, "f('a\\nb\\'c')", {}, null);
  assert.deepStrictEqual(calls, ["a\nb'c"]);
  const err = console.error; console.error = () => {};
  run(root, "f(globalThis.process.exit())", {}, null);
  run(root, "alert(1); f('x')", {}, null);
  console.error = err;
  assert.strictEqual(calls.length, 1);
});
