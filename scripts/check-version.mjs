#!/usr/bin/env node
// Verifies the single application version is identical everywhere:
//   package.json, src-tauri/Cargo.toml, src-tauri/Cargo.lock (rew13), src-tauri/tauri.conf.json
// and, with --tag vX.Y.Z, that it matches the release tag.
//
//   node scripts/check-version.mjs [--tag v1.2.3]

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (p) => readFileSync(join(root, p), 'utf8');

export function collectVersions() {
  const cargoToml = read('src-tauri/Cargo.toml').match(/^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m)?.[1];
  const cargoLock = read('src-tauri/Cargo.lock').match(/name = "rew13"\nversion = "([^"]+)"/)?.[1];
  return {
    'package.json': JSON.parse(read('package.json')).version,
    'src-tauri/Cargo.toml': cargoToml,
    'src-tauri/Cargo.lock': cargoLock,
    'src-tauri/tauri.conf.json': JSON.parse(read('src-tauri/tauri.conf.json')).version,
  };
}

const SEMVER = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$/;

export function check(versions, tag) {
  const errors = [];
  for (const [file, v] of Object.entries(versions)) {
    if (!v) errors.push(`${file}: version not found`);
    else if (!SEMVER.test(v)) errors.push(`${file}: "${v}" is not a valid semantic version`);
  }
  const distinct = new Set(Object.values(versions).filter(Boolean));
  if (distinct.size > 1) {
    errors.push('versions differ:\n' + Object.entries(versions).map(([f, v]) => `  ${f.padEnd(28)} ${v}`).join('\n'));
  }
  if (tag !== undefined) {
    if (!/^v\d+\.\d+\.\d+/.test(tag)) errors.push(`tag "${tag}" must look like vMAJOR.MINOR.PATCH`);
    else if (distinct.size === 1 && tag !== `v${[...distinct][0]}`) {
      errors.push(`tag ${tag} does not match application version v${[...distinct][0]}`);
    }
  }
  return errors;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const i = process.argv.indexOf('--tag');
  const tag = i > -1 ? process.argv[i + 1] : undefined;
  const versions = collectVersions();
  const errors = check(versions, tag);
  if (errors.length) {
    console.error('Version check FAILED:\n' + errors.map((e) => `- ${e}`).join('\n'));
    process.exit(1);
  }
  console.log(`Version check OK: ${Object.values(versions)[0]}${tag ? ` (tag ${tag})` : ''}`);
}
