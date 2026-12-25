// The install scripts, run the way people run them, against a made-up GitHub on this computer and in a home of their own: what they put where, and everything they refuse.
// Usage: node tests/install.mjs path/to/the/program        On Windows it also changes your own Path, and puts it back.
import { spawn, spawnSync } from 'node:child_process'; import crypto from 'node:crypto'; import fs from 'node:fs'; import http from 'node:http'; import os from 'node:os'; import path from 'node:path'; import { mine, put } from '../packaging/names.mjs'; import { pack } from '../packaging/zip.mjs';
const bin = ['', '.exe'].map((x) => path.resolve(process.argv[2]) + x).find((x) => fs.existsSync(x)), sys = process.platform, win = sys === 'win32', mac = sys === 'darwin', root = fs.mkdtempSync(path.join(os.tmpdir(), 'install-')), { title, id, repo } = mine, V = spawnSync(bin, ['--version'], { encoding: 'utf8' }).stdout.trim().split(' ')[1]; let ok = 0, bad = 0;
const is = (w, c, x) => { c ? ok++ : bad++; if (!c || process.env.ALL) console.log(`${c ? 'ok  ' : 'FAIL'} ${w}${c ? '' : ' -> ' + (typeof x === 'string' ? x : JSON.stringify(x))?.slice(0, 1500)}`); }, sha = (b) => crypto.createHash('sha256').update(b).digest('hex');

/* the file people download, made the way the release job makes it */
const name = win ? mine.windows : mac ? mine.mac : mine.linux, d = path.join(root, 'made'); fs.mkdirSync(d);
function make(program) {
  const at = path.join(d, 'x'); fs.rmSync(at, { recursive: true, force: true }); fs.mkdirSync(at); const run = (...a) => { const r = spawnSync(a[0], a.slice(1), { cwd: at, encoding: 'utf8' }); if (r.status) throw Error(a.join(' ') + r.stderr); };
  if (win) return pack([{ name: `${title}/${id}.exe`, data: fs.readFileSync(program), run: true }, { name: title + '/LICENSE.md', data: fs.readFileSync('LICENSE.md') }]);
  if (mac) { const c = path.join(at, title + '.app/Contents/MacOS'); fs.mkdirSync(c, { recursive: true }); fs.copyFileSync(program, path.join(c, id)); fs.writeFileSync(path.join(c, 'open'), put('open'), { mode: 0o755 }); fs.writeFileSync(path.join(c, '../Info.plist'), put('Info.plist', { ...mine, version: V })); run('codesign', '--force', '-s', '-', path.join(c, id)); run('codesign', '--force', '-s', '-', title + '.app'); run('ditto', '-c', '-k', '--keepParent', title + '.app', '../out'); }
  else { fs.copyFileSync(program, path.join(at, id)); fs.chmodSync(path.join(at, id), 0o755); fs.copyFileSync('packaging/icon.png', path.join(at, id + '.png')); fs.copyFileSync('LICENSE.md', path.join(at, 'LICENSE.md')); run('tar', '-czf', '../out', id, id + '.png', 'LICENSE.md'); }
  return fs.readFileSync(path.join(d, 'out'));
}
const good = make(bin);

/* GitHub's machines have libraries that other people's computers don't, so a program that borrows one opens there and nowhere else */
const asks = win ? fs.readFileSync(bin, 'latin1').match(/\b[\w.-]+\.dll\b/gi) ?? [] : [...spawnSync(...(mac ? ['otool', ['-L', bin]] : ['ldd', [bin]]), { encoding: 'utf8' }).stdout.matchAll(/^\s+(\S+)/gm)].map((x) => x[1]), known = win ? /^(?!.*(vcruntime|msvcp|libgcc|libstdc|libwinpthread))/i : mac ? /^\/(usr\/lib|System\/Library)\// : /^(\/lib\S*\/)?(linux-vdso|ld-linux\S*|lib(c|m|gcc_s))\.so/;
is('it borrows nothing that a computer may not have', asks.length > 1 && asks.every((x) => known.test(x)), asks.filter((x) => !known.test(x)));

/* GitHub */
const G = {}, calm = () => Object.assign(G, { file: good, sums: null, to: (b) => `${b}/releases/tag/v${V}`, built: [200, '{\n  "attestations": [\n    {\n      "bundle": {}\n    }\n  ]\n}'], asked: [] }); calm();
const srv = http.createServer((q, r) => { G.asked.push(q.url); const base = `http://127.0.0.1:${srv.address().port}/${repo}`, say = (s, b = '', h = {}) => { r.writeHead(s, h); r.end(b); }; const u = q.url;
  if (u === '/install.sh' || u === '/install.ps1') return say(200, fs.readFileSync('.' + u), { 'content-type': 'text/plain; charset=utf-8' });
  if (u === `/${repo}/releases/latest`) { const to = G.to(base); return to ? say(302, '', { location: to }) : say(500); }
  if (u === `/${repo}/releases/download/v${V}/${name}`) return say(200, G.file); if (u === `/${repo}/releases/download/v${V}/SHA256SUMS.txt`) return say(200, G.sums ?? `${sha(Buffer.from('other'))}  other.zip\n${sha(good)}  ${name}\n`);
  if (u.startsWith(`/repos/${repo}/attestations/sha256:`)) return u.endsWith(sha(G.file)) ? say(G.built[0], G.built[1], { 'content-type': 'application/json' }) : say(200, '{"attestations":[]}', { 'content-type': 'application/json' });
  say(404); });
await new Promise((r) => srv.listen(0, '127.0.0.1', r)); const site = `http://127.0.0.1:${srv.address().port}`;

/* a home */
const home = path.join(root, 'a home'), L = path.join(home, 'Local'), R = path.join(home, 'Roaming'), at = win ? path.join(L, 'Programs', title, id + '.exe') : mac ? path.join(home, 'Applications', title + '.app/Contents/MacOS', id) : path.join(home, '.local/lib', id, id), menu = win ? path.join(R, 'Microsoft/Windows/Start Menu/Programs', title + '.lnk') : path.join(home, '.local/share/applications', id + '.desktop'), data = win ? path.join(L, title) : mac ? path.join(home, 'Library/Application Support', title) : path.join(home, '.local/share', id);
for (const x of [data, R]) fs.mkdirSync(x, { recursive: true }); fs.writeFileSync(path.join(data, 'practice.json'), 'theirs');
const keep = ['PATH', 'Path', 'SystemRoot', 'SYSTEMROOT', 'PATHEXT', 'COMSPEC', 'PROCESSOR_ARCHITECTURE', 'PSModulePath', 'TMPDIR', 'USERNAME', 'USERPROFILE', 'windir'], env = { ...Object.fromEntries(keep.filter((k) => process.env[k]).map((k) => [k, process.env[k]])), HOME: home, LOCALAPPDATA: L, APPDATA: R, TEMP: root, TMP: root, INSTALL_TEST_SITE: site };
const go = (cmd, args, input, e = env) => new Promise((r) => { const p = spawn(cmd, args, { env: e, stdio: ['pipe', 'pipe', 'pipe'] }); let o = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (x) => { o += x; }); p.once('close', (code) => r({ code, o: o.replaceAll('\r', '') })); p.once('error', (x) => r({ code: -1, o: String(x) })); p.stdin.on('error', () => {}); p.stdin.end(input); });
/** The line from the page, with a word at the end or without. */
const shell = process.env.SHELL_PS || 'powershell', line = (...a) => win ? go(shell, ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', a.length ? `& ([scriptblock]::Create((irm ${site}/install.ps1))) ${a.map((x) => ({ remove: '-Remove', '--no-open': '-NoOpen' }[x] ?? `-Version '${x}'`)).join(' ')}` : `irm ${site}/install.ps1 | iex`]) : go('sh', ['-c', 'curl -fsSL "$0" | sh -s -- "$@"', site + '/install.sh', ...a]);
const says = () => { const r = spawnSync(at, ['--version'], { encoding: 'utf8' }); return r.stdout?.trim(); }, files = () => fs.readdirSync(home, { recursive: true }).map(String).sort().join('\n'), empty = files(), theirs = () => fs.readFileSync(path.join(data, 'practice.json'), 'utf8') === 'theirs';
const userPath = () => win ? spawnSync('powershell', ['-NoProfile', '-Command', "(Get-Item HKCU:\\Environment).GetValue('Path','','DoNotExpandEnvironmentNames')"], { encoding: 'utf8' }).stdout.trim() : '', was = userPath();
try {
  // Nothing there yet, and everything that has to be refused.
  let r; const no = async (what, want, change = {}, ...a) => { calm(); Object.assign(G, change); const before = files(); r = await line('--no-open', ...a); is(`${what}: it says so`, want.test(r.o), r); is(`${what}: nothing is installed`, files() === before && theirs(), files()); };
  await no('no release yet', /no version to download yet/, { to: (b) => b + '/releases' }); await no('GitHub is down', /made no sense|couldn.t reach/, { to: () => null }); await no('it sends us somewhere else', /made no sense/, { to: () => 'http://evil.example/releases/tag/v9.9.9' }); await no('a version with a path in it', /isn.t a version|made no sense/, { to: (b) => `${b}/releases/tag/v1.0.0/../../../x` }); is('and nothing was downloaded', !G.asked.some((x) => x.includes('/download/')), G.asked);
  await no('a version that doesn’t exist', /couldn.t download/, {}, '9.9.9'); await no('a version that isn’t one', /isn.t a version/, {}, '1.0; echo');
  await no('half a file', /isn.t the one in the release/, { file: good.subarray(0, good.length >> 1) }); await no('another file', /isn.t the one in the release/, { file: Buffer.concat([good, Buffer.from('x')]) }); await no('a list without our file', /isn.t the one in the release/, { sums: `${sha(good)}  other.zip\n` }); await no('an empty list', /isn.t the one in the release/, { sums: '\n' });
  { const swapped = Buffer.concat([good, Buffer.from('\0')]); await no('someone changed the file and the list', /didn.t build this file/, { file: swapped, sums: `${sha(swapped)}  ${name}\n`, built: [200, '{"attestations":[]}'] }); } await no('GitHub never heard of it', /didn.t build this file/, { built: [404, '{"message":"Not Found"}'] });
  // A whole install.
  calm(); r = await line('--no-open'); is('it installs', says() === `${id} ${V}` && /Checked: GitHub built this file/.test(r.o), r); is('nothing is left behind', !fs.readdirSync(root).some((x) => x.startsWith(id + '-') || x.startsWith('tmp.')) && !/\.(new|old)\b/.test(files()), files()); is('it’s in the menu', mac || fs.existsSync(menu)); is('it says where it is', r.o.includes(path.join('a home', '')) || r.o.includes('a home'), r);
  if (!win) is('typing its name works', spawnSync(path.join(home, '.local/bin', id), ['--version'], { encoding: 'utf8' }).stdout.trim() === `${id} ${V}`); else is('typing its name works in a new terminal', userPath().split(';').includes(path.dirname(at)), userPath());
  if (!win && !mac) { const t = fs.readFileSync(menu, 'utf8'); is('the menu entry opens this one', t.includes(`Name=${title}\n`) && t.includes(`Exec="${at}"\nIcon=${id}\n`) && fs.existsSync(path.join(home, '.local/share/icons/hicolor/512x512/apps', id + '.png')), t); }
  // The next version, and one that has to be refused, on top of the one that's there.
  fs.writeFileSync(path.join(path.dirname(at), 'old-file'), ''); r = await line(); is('again: a new one in the place of the old one', says() === `${id} ${V}` && !fs.existsSync(path.join(path.dirname(at), 'old-file')) && !/Opening it/.test(r.o), r); if (win) is('and Path has it once', userPath().split(';').filter((x) => x === path.dirname(at)).length === 1, userPath());
  await no('a bad file over a good one', /isn.t the one in the release/, { file: Buffer.concat([good, Buffer.from('x')]) }); is('the old one still works', says() === `${id} ${V}`);
  calm(); G.built = [503, 'oops']; r = await line('--no-open', 'v' + V); is('GitHub can’t say who built it: it says so and goes on', /couldn.t say right now/.test(r.o) && says() === `${id} ${V}`, r); calm(); G.built = [200, '<html>']; r = await line('--no-open'); is('an answer that isn’t one doesn’t count as a yes', /couldn.t say right now/.test(r.o) && !/Checked/.test(r.o), r);
  if (!win) { const fake = path.join(d, 'fake'); fs.writeFileSync(fake, `#!/bin/sh\necho ${id} 0.0.0\n`, { mode: 0o755 }); if (!mac) { const f = make(fake); await no('another program inside', /says it’s “\S+ 0\.0\.0”/, { file: f, sums: `${sha(f)}  ${name}\n` }); is('the old one still works', says() === `${id} ${V}`); }
    // Half a script, cut anywhere, does nothing at all.
    calm(); const s = fs.readFileSync('install.sh'), end = s.lastIndexOf('main "$@"'), b = files(); for (let i = 1; i <= 40; i++) await go('sh', [], s.subarray(0, Math.floor(end * i / 40))); is('half a script does nothing', files() === b && !G.asked.length, G.asked);
    // A curl that only writes down where it was sent.
    const spy = path.join(d, 'spy'), others = ['http://evil.example', 'http://127.0.0.1:80@evil.example', 'http://127.0.0.1.evil.example:80', 'http://127.0.0.1:', `${site}/x`, 'x']; fs.mkdirSync(spy); fs.writeFileSync(path.join(spy, 'curl'), '#!/bin/sh\necho "$*" >>"$0.sent"\nexit 7\n', { mode: 0o755 });
    for (const x of others) await go('sh', ['install.sh', '--no-open'], '', { ...env, INSTALL_TEST_SITE: x, PATH: `${spy}:${env.PATH}` }); const sent = fs.readFileSync(path.join(spy, 'curl.sent'), 'utf8').trim().split('\n'); is('no other address is taken from outside', sent.length === others.length && sent.every((x) => x.includes('--proto =https ') && x.endsWith(` https://github.com/${repo}/releases/latest`)), sent);
    r = await go('sh', ['install.sh', '--no-open'], '', { ...env, SUDO_USER: 'me' }); is('not with sudo', /without sudo/.test(r.o), r); }
  // Off again. What's theirs stays.
  r = await line('remove'); is('it goes away', files() === empty || ![id + '.exe', `lib/${id}/`, title + '.app', id + '.desktop', 'bin/' + id, title + '.lnk'].some((x) => files().replaceAll('\\', '/').includes(x)), files()); is('and leaves their bets', theirs() && r.o.includes('still in'), r); if (win) is('and Path as it was', userPath() === was, [userPath(), was]);
} catch (x) { is('it ran', false, x.stack); } finally { srv.closeAllConnections(); srv.close(); fs.rmSync(root, { recursive: true, force: true, maxRetries: 5 }); }
console.log(`${ok} right, ${bad} wrong`); process.exit(bad ? 1 : 0);
