// Makes willcall.mcpb: one file for Mac, Windows and Linux that Claude Desktop installs when someone opens it.
// Usage: node packaging/bundle.mjs <version> <willcall for Linux> <for Mac> <for Windows> <licenses folder> <out.mcpb>
import { spawnSync } from 'node:child_process'; import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import { pack } from './zip.mjs';
const [version, linux, mac, windows, licenses, out] = process.argv.slice(2), here = import.meta.dirname, top = path.dirname(here), read = (f) => fs.readFileSync(path.join(here, f));
if (!out || !/^\d+\.\d+\.\d+$/.test(version)) { console.error('Usage: node packaging/bundle.mjs <version> <linux> <mac> <windows> <licenses> <out.mcpb>'); process.exit(2); }
// The tools people see before they say yes come from the program itself, so the two can't differ. In an empty home, or a Willcall that's open here would answer for it.
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'willcall-')), me = { linux, darwin: mac, win32: windows }[process.platform], said = spawnSync(path.resolve(me), ['mcp'], { input: '{"jsonrpc":"2.0","id":1,"method":"tools/list"}\n', encoding: 'utf8', timeout: 20000, env: { ...process.env, HOME: home, LOCALAPPDATA: home, XDG_DATA_HOME: home } }), tools = JSON.parse(said.stdout).result.tools.map((t) => ({ name: t.name, description: t.title }));
fs.rmSync(home, { recursive: true, force: true });
const m = { ...JSON.parse(read('manifest.json')), version, tools };
fs.writeFileSync(out, pack([
  { name: 'manifest.json', data: Buffer.from(JSON.stringify(m, null, 2) + '\n') }, { name: 'icon.png', data: read('icon.png') }, { name: 'LICENSE.md', data: fs.readFileSync(path.join(top, 'LICENSE.md')) },
  ...fs.readdirSync(licenses).sort().map((f) => ({ name: 'licenses/' + f, data: fs.readFileSync(path.join(licenses, f)) })),
  ...[['linux/willcall', linux], ['mac/willcall', mac], ['windows/willcall.exe', windows]].map(([n, f]) => ({ name: 'server/' + n, data: fs.readFileSync(f), run: true })),
]));
console.log(`${out}: ${(fs.statSync(out).size / 1e6).toFixed(1)} MB, ${tools.length} tools`);
