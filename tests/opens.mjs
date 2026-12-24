// Opens a finished program the way someone who downloaded it would: in an empty home, with --quiet. Then it looks at the page, asks an agent's question and closes it.
// Usage: node tests/opens.mjs path/to/willcall 0.2.0
import { spawn } from 'node:child_process'; import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import { knock } from './knock.mjs';
const [bin, version] = process.argv.slice(2), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'willcall-opens-')), at = 'http://127.0.0.1:8947', sleep = (t) => new Promise((r) => setTimeout(r, t)); let bad = 0;
const is = (w, c, x) => { console.log(`${c ? 'ok  ' : 'FAIL'} ${w}${c ? '' : ' -> ' + JSON.stringify(x)?.slice(0, 600)}`); bad += !c; };
if (await fetch(at).catch(() => 0)) { console.log('Something is at port 8947 already. Close it first.'); process.exit(1); }
const p = spawn(path.resolve(bin), ['--quiet'], { env: { ...process.env, HOME: dir, LOCALAPPDATA: dir, XDG_DATA_HOME: dir }, stdio: ['ignore', 'ignore', 'inherit'] }), over = new Promise((r) => { p.once('exit', r); p.once('error', (e) => r(e.message)); });
try {
  let up; for (let i = 0; i < 150 && !up && p.exitCode === null; i++) { await sleep(200); up = await fetch(at).catch(() => 0); } is('it starts and answers', up?.status === 403, [up?.status, p.exitCode]);
  const f = fs.readdirSync(dir, { recursive: true }).map(String).find((x) => path.basename(x) === 'local.json'), l = JSON.parse(fs.readFileSync(path.join(dir, f))), go = await knock(at, l.launch), cookie = (await fetch(go.replace('localhost', '127.0.0.1'), { redirect: 'manual' })).headers.getSetCookie()[0].split(';')[0];
  const r = await fetch(at + '/agents', { headers: { cookie } }), t = await r.text(); is('its page opens', r.status === 200 && /Connect your agents/.test(t), t); is(`and says version ${version}`, t.includes(`Version ${version}.`), t.match(/Version [^<]*/)?.[0]);
  const a = await (await fetch(at + '/mcp', { method: 'POST', headers: { authorization: 'Bearer ' + l.agent, 'content-type': 'application/json' }, body: '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}' })).json(); is('an agent gets the same version', a.result?.serverInfo?.version === version, a);
  await fetch(at + '/api/quit', { method: 'POST', headers: { cookie, 'content-type': 'application/json', 'sec-fetch-site': 'same-origin' }, body: '{}' }); const c = await Promise.race([over, sleep(10000).then(() => 'still open')]); is('Quit closes it', c === 0, c);
} catch (x) { is('it opened', false, x.stack); } finally { p.kill(); await Promise.race([over, sleep(3000)]); try { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5 }); } catch { /* something still has it open */ } }
process.exit(bad ? 1 : 0);
