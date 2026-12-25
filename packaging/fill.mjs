// Makes a release's package files, with its version and checksums, in a new folder. It also puts that version in the plugin here: commit that once the release is out.
// Usage: node packaging/fill.mjs 0.3.0 path/to/SHA256SUMS.txt <new folder>
import crypto from 'node:crypto'; import fs from 'node:fs'; import path from 'node:path'; import { mine, put } from './names.mjs';
const [version, sums, out] = process.argv.slice(2), here = import.meta.dirname; if (!out || !/^\d+\.\d+\.\d+$/.test(version) || fs.existsSync(out)) { console.error('Usage: node packaging/fill.mjs <version> <SHA256SUMS.txt> <new folder>'); process.exit(2); }
const has = Object.fromEntries(fs.readFileSync(sums, 'utf8').trim().split('\n').map((l) => l.trim().split(/\s+\*?/)).map(([h, f]) => [f, h])), v = { ...mine, version };
for (const f of ['mac', 'linux', 'windows', 'bundle']) { const h = has[mine[f]]; if (!/^[0-9a-f]{64}$/.test(h ?? '')) throw Error(`no checksum for ${mine[f]}`); v[f + '.sha256'] = h; v[f + '.SHA256'] = h.toUpperCase(); }
v['menu.sha256'] = crypto.createHash('sha256').update(put('aur.desktop', v)).digest('hex');
const files = { [`homebrew/${mine.id}.rb`]: 'homebrew.rb', [`scoop/${mine.scoop}`]: 'scoop.json', 'server.json': 'server.json', 'aur/PKGBUILD': 'PKGBUILD', 'aur/.SRCINFO': 'SRCINFO', [`aur/${mine.id}.desktop`]: 'aur.desktop', ...Object.fromEntries(['', '.installer', '.locale.en-US'].map((x) => [`winget/${mine.winget}${x}.yaml`, `winget${x}.yaml`])) }, texts = Object.entries(files).map(([to, from]) => [path.join(out, to), put(from, v)]);
// The plugin is read straight from this repository, so it has to say everything itself.
const N = '\\d+\\.\\d+\\.\\d+', edit = (f, ...rules) => { const p = path.join(here, 'plugin', f); let t = fs.readFileSync(p, 'utf8'); for (const [what, to] of rules) { const r = new RegExp(what); if (!r.test(t)) throw Error(`${f}: nothing looks like ${what}`); t = t.replace(r, to); } texts.push([p, t]); }, number = [`"version": "${N}"`, `"version": "${version}"`];
edit('plugin.json', number); edit('.claude-plugin/plugin.json', number, [`releases/download/v${N}/`, `releases/download/v${version}/`]);
for (const [f, t] of texts) { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, t); console.log(f); }
fs.copyFileSync(path.join(here, '../LICENSE.md'), path.join(here, 'plugin/LICENSE.md'));
