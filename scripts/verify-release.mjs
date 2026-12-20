#!/usr/bin/env node
// Verifies a DRAFT GitHub Release is complete and consistent before it is published,
// so installed apps never read a latest.json that points at missing/unsigned assets.
//
//   node scripts/verify-release.mjs v1.2.3     (needs `gh` and GH_TOKEN)

import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const REQUIRED_PLATFORMS = ['darwin-aarch64', 'darwin-x86_64'];

/**
 * Pure verification. Returns a list of problems (empty = OK).
 * @param {{tag:string, release:{isDraft:boolean, assets:{name:string}[]}, manifest:any, sigs?:Record<string,string>}} input
 *   `sigs` maps updater-bundle asset name -> contents of its .sig asset.
 */
export function verify({ tag, release, manifest, sigs = {} }) {
  const problems = [];
  const names = new Set(release.assets.map((a) => a.name));
  const version = tag.replace(/^v/, '');

  if (!release.isDraft) problems.push('release is not a draft');
  if (![...names].some((n) => n.endsWith('.dmg'))) problems.push('no .dmg installer uploaded');
  if (!names.has('latest.json')) problems.push('latest.json was not uploaded');
  if (![...names].some((n) => n.endsWith('.app.tar.gz'))) problems.push('no .app.tar.gz updater bundle uploaded');

  if (!manifest) return [...problems, 'latest.json missing or unreadable'];
  if (manifest.version !== version) problems.push(`latest.json version "${manifest.version}" != tag version "${version}"`);
  if (!manifest.pub_date || Number.isNaN(Date.parse(manifest.pub_date))) problems.push('latest.json pub_date missing/invalid');

  for (const platform of REQUIRED_PLATFORMS) {
    const entry = manifest.platforms?.[platform];
    if (!entry) { problems.push(`latest.json has no "${platform}" entry`); continue; }
    if (!entry.signature || entry.signature.trim() === '') problems.push(`${platform}: signature is empty (unsigned artifact)`);
    if (!entry.url?.startsWith('https://')) { problems.push(`${platform}: url must be https`); continue; }
    const asset = decodeURIComponent(entry.url.split('/').pop());
    if (!names.has(asset)) problems.push(`${platform}: url points at "${asset}", which is not a release asset`);
    if (!entry.url.includes(`/${tag}/`)) problems.push(`${platform}: url does not reference release ${tag}`);
    const sigText = sigs[asset];
    if (sigText !== undefined && sigText.trim() !== entry.signature.trim()) {
      problems.push(`${platform}: signature in latest.json differs from ${asset}.sig`);
    }
  }
  return problems;
}

function gh(args) {
  return execFileSync('gh', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const tag = process.argv[2];
  if (!tag) { console.error('usage: verify-release.mjs <tag>'); process.exit(2); }
  const repo = process.env.GITHUB_REPOSITORY;
  const base = repo ? ['--repo', repo] : [];

  const release = JSON.parse(gh(['release', 'view', tag, ...base, '--json', 'isDraft,assets']));
  let manifest = null;
  try { manifest = JSON.parse(gh(['release', 'download', tag, ...base, '-p', 'latest.json', '-O', '-'])); } catch { /* reported by verify */ }

  const sigs = {};
  for (const a of release.assets.filter((a) => a.name.endsWith('.app.tar.gz.sig'))) {
    sigs[a.name.replace(/\.sig$/, '')] = gh(['release', 'download', tag, ...base, '-p', a.name, '-O', '-']);
  }

  const problems = verify({ tag, release, manifest, sigs });
  if (problems.length) {
    console.error(`Release ${tag} verification FAILED:\n` + problems.map((p) => `- ${p}`).join('\n'));
    process.exit(1);
  }
  console.log(`Release ${tag} verified: ${release.assets.length} assets, manifest ${manifest.version}`);
}
