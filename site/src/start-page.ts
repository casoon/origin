// Shared data for the English and German start pages: both read the same numbers and
// commands. Counts come from the repository at build time (relative to site/, where the
// build runs), so they cannot drift from it.
import { readdirSync, readFileSync } from 'node:fs';
import { parseChangelog } from '@casoon/pages-theme/lib/changelog';
import config from 'virtual:casoon-pages/config';

// The crates `scripts/publish-crates.sh` releases, one `"name:dir"` entry each.
const publishScript = readFileSync('../scripts/publish-crates.sh', 'utf8');
const crateList = publishScript.match(/^crates=\(\n([\s\S]*?)\n\)/m)?.[1];
if (!crateList) throw new Error('crates=( … ) not found in scripts/publish-crates.sh');

export const counts = {
  crates: crateList.split('\n').filter((line) => /^\s*"origin-[a-z-]+:/.test(line)).length,
  rules: readFileSync('../ARCHITECTURE.md', 'utf8')
    .split('\n')
    .filter((line) => /^\d+\. \*\*/.test(line)).length,
  adrs: readdirSync('../adr').filter((file) => /^\d{4}-.*\.md$/.test(file)).length,
  // The variants of `SecurityProfile` in crates/origin-manifest/src/profile.rs.
  profiles: new Set(
    readFileSync('../crates/origin-manifest/src/profile.rs', 'utf8').match(/Self::[A-Z]\w+ => "[a-z-]+"/g)
  ).size,
};

export const install = [
  { label: 'origin', command: 'cargo install origin-kit' },
  { label: 'git', command: 'git clone https://github.com/casoon/origin' },
  { label: 'cargo', command: 'cargo add origin-app origin-tauri' },
  { label: 'pnpm', command: 'pnpm add @casoon/origin-client @casoon/origin-ui' },
];

export const quickstart = `git clone https://github.com/casoon/origin
cd origin
pnpm install
cargo xtask demo`;

// Skip "Unreleased": it has no version to show as "New in v…" yet.
export const latestRelease = config.changelog
  ? parseChangelog(readFileSync(config.changelog, 'utf8')).find(
      (r) => r.version.toLowerCase() !== 'unreleased'
    )
  : undefined;
