#!/usr/bin/env node
// Sets the application version in every file that carries it.
//
//   node scripts/set-version.mjs 1.2.3
//   node scripts/set-version.mjs patch|minor|major
//
// Cargo.lock is refreshed by `cargo` afterwards (the release script does this).

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const path = (p) => join(root, p);

const pkg = JSON.parse(readFileSync(path('package.json'), 'utf8'));
const arg = process.argv[2];
if (!arg) {
  console.error('Usage: set-version.mjs <x.y.z|patch|minor|major>');
  process.exit(1);
}

function bump(current, kind) {
  const [maj, min, pat] = current.split(/[.-]/).map(Number);
  return { major: `${maj + 1}.0.0`, minor: `${maj}.${min + 1}.0`, patch: `${maj}.${min}.${pat + 1}` }[kind];
}

const version = ['major', 'minor', 'patch'].includes(arg) ? bump(pkg.version, arg) : arg;
if (!/^\d+\.\d+\.\d+$/.test(version)) {
  console.error(`"${version}" is not MAJOR.MINOR.PATCH`);
  process.exit(1);
}

pkg.version = version;
writeFileSync(path('package.json'), JSON.stringify(pkg, null, 2) + '\n');

const conf = JSON.parse(readFileSync(path('src-tauri/tauri.conf.json'), 'utf8'));
conf.version = version;
writeFileSync(path('src-tauri/tauri.conf.json'), JSON.stringify(conf, null, 2) + '\n');

const cargo = readFileSync(path('src-tauri/Cargo.toml'), 'utf8');
writeFileSync(
  path('src-tauri/Cargo.toml'),
  cargo.replace(/^(\[package\][\s\S]*?^version\s*=\s*)"[^"]+"/m, `$1"${version}"`),
);

const lock = readFileSync(path('src-tauri/Cargo.lock'), 'utf8');
writeFileSync(path('src-tauri/Cargo.lock'), lock.replace(/(name = "rew13"\nversion = )"[^"]+"/, `$1"${version}"`));

console.log(version);
