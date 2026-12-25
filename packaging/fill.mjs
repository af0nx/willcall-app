// Writes a release's version and checksums into every package file here. Run it once the release has its files, and commit what changes.
// Usage: node packaging/fill.mjs 0.3.0 path/to/SHA256SUMS.txt
import fs from 'node:fs'; import path from 'node:path';
const [version, sums] = process.argv.slice(2), here = import.meta.dirname; if (!sums || !/^\d+\.\d+\.\d+$/.test(version)) { console.error('Usage: node packaging/fill.mjs <version> <SHA256SUMS.txt>'); process.exit(2); }
const has = Object.fromEntries(fs.readFileSync(sums, 'utf8').trim().split('\n').map((l) => l.trim().split(/\s+\*?/)).map(([h, f]) => [f, h])), of = (f) => { if (!/^[0-9a-f]{64}$/.test(has[f] ?? '')) throw Error(`no checksum for ${f}`); return has[f]; };
const mac = of('willcall-mac.zip'), linux = of('willcall-linux-x86_64.tar.gz'), windows = of('willcall-windows-x86_64.zip'), bundle = of('willcall.mcpb'), N = '\\d+\\.\\d+\\.\\d+', H = '[0-9a-fA-F]{64}';
/** Every rule has to change something it knows. If a file no longer looks like that, stop: half a package is worse than none. */
function fill(file, ...rules) { const p = path.join(here, file); let t = fs.readFileSync(p, 'utf8'); for (const [what, to] of rules) { const r = new RegExp(what, 'gm'); if (!r.test(t)) throw Error(`${file}: nothing looks like ${what}`); t = t.replace(r, to); } fs.writeFileSync(p, t); console.log(file); }
const at = [`releases/download/v${N}/`, `releases/download/v${version}/`], json = [`"version": "${N}"`, `"version": "${version}"`];
fill('homebrew/willcall.rb', [`version "${N}"`, `version "${version}"`], at, [`"${H}" # mac`, `"${mac}" # mac`], [`"${H}" # linux`, `"${linux}" # linux`]);
fill('scoop/willcall.json', json, at, [`"hash": "${H}"`, `"hash": "${windows}"`]);
fill('winget/af0nx.Willcall.yaml', [`^PackageVersion: ${N}`, `PackageVersion: ${version}`]);
fill('winget/af0nx.Willcall.installer.yaml', [`^PackageVersion: ${N}`, `PackageVersion: ${version}`], at, [`InstallerSha256: ${H}`, `InstallerSha256: ${windows.toUpperCase()}`]);
fill('winget/af0nx.Willcall.locale.en-US.yaml', [`^PackageVersion: ${N}`, `PackageVersion: ${version}`], [`releases/tag/v${N}`, `releases/tag/v${version}`]);
fill('aur/PKGBUILD', [`^pkgver=${N}`, `pkgver=${version}`], ['^pkgrel=\\d+', 'pkgrel=1'], [`^sha256sums=\\('${H}'`, `sha256sums=('${linux}'`]);
fill('aur/.SRCINFO', [`pkgver = ${N}`, `pkgver = ${version}`], ['pkgrel = \\d+', 'pkgrel = 1'], at, [`willcall-${N}\\.tar`, `willcall-${version}.tar`], [`(source = willcall-[^\\n]*\\n(?:[^\\n]*\\n)*?\\tsha256sums = )${H}`, `$1${linux}`]);
fill('server.json', json, at, [`"fileSha256": "${H}"`, `"fileSha256": "${bundle}"`]);
fill('plugin/plugin.json', json); fill('plugin/.claude-plugin/plugin.json', json, at);
fs.copyFileSync(path.join(here, '../LICENSE.md'), path.join(here, 'plugin/LICENSE.md'));
