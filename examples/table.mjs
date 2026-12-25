// Runs every maker in this folder through the lab, and prints the table that's in examples/README.md.
//     node examples/table.mjs                    300 games each. Then paste it into the README
//     node examples/table.mjs --check            the same, and fails when the README says something else
//     node examples/table.mjs --games 60         a quick look: does every one still work?
// agent.py and player.py aren't makers: one bets by itself, with an account of its own, and the other plays in an AI league.
// Two files with the same name are the same idea, so they have to get the same result.
import { execFile, spawn } from 'node:child_process'; import fs from 'node:fs'; import net from 'node:net'; import path from 'node:path';
const here = import.meta.dirname, arg = (k) => process.argv[process.argv.indexOf(k) + 1], games = process.argv.includes('--games') ? arg('--games') : '300';
const bin = process.env.BIN || 'target/release/willcall', runs = { '.py': process.platform === 'win32' ? 'python' : 'python3', '.js': 'node' }, sleep = (t) => new Promise((r) => setTimeout(r, t));
const free = () => new Promise((r) => { const s = net.createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => r(port)); }); });
const lab = (who) => new Promise((r) => execFile(bin, ['try-maker', who, '--games', games], (bad, out, err) => r({ bad, out, err })));
/** One line of the lab's table: [saved, came in line, moves a game]. */
const line = (out, name) => out.split('\n').find((l) => l.startsWith(`  ${name} `))?.slice(24).trim().split(/\s{2,}/);
let wrong = 0; const fail = (why) => { wrong++; console.error(`FAIL ${why}`); };

async function one(file) {
  // The first one people see is as short as it gets, so its port is written inside.
  const port = file === 'maker.py' ? 9000 : await free(), p = spawn(runs[path.extname(file)], [path.join(here, file), String(port)], { stdio: ['ignore', 'ignore', 'inherit'] }), up = () => new Promise((r) => { const s = net.connect(port, '127.0.0.1', () => { s.destroy(); r(true); }).on('error', () => r(false)); });
  try {
    for (let i = 0; i < 100 && !(await up()); i++) await sleep(100);
    const { bad, out, err } = await lab(`http://127.0.0.1:${port}`), row = line(out, 'your maker');
    if (bad || !row) fail(`${file}: ${err || out}`); else if (/made no sense|no price, so/.test(out)) fail(`${file} gave answers nobody can use:\n${out}`);
    return { file, row };
  } finally { p.kill(); }
}
const files = fs.readdirSync(here).filter((f) => runs[path.extname(f)] && !['agent.py', 'player.py'].includes(f)).sort(), all = [];
// A few at a time, so nobody's maker looks slow because of the others.
await Promise.all(Array.from({ length: 3 }, async () => { for (let f; (f = files.shift());) all.push(await one(f)); }));
const ideas = Map.groupBy(all.sort((a, b) => a.file.localeCompare(b.file)), (x) => path.parse(x.file).name), rows = [];
for (const l of ideas.values()) { if (l.some((x) => String(x.row) !== String(l[0].row))) fail(`${l.map((x) => `${x.file}: ${x.row}`).join(', ')}. The same idea, and not the same result`); rows.push([l.map((x) => `[\`${x.file}\`](${x.file})`).join(' '), l[0].row ?? []]); }
const { out } = await lab('app'); rows.push(['the app’s own', line(out, 'the app’s own maker') ?? []]); rows.push(['staying in one place, inside the app', line(out, 'staying still') ?? []]);
rows.sort((a, b) => parseFloat(b[1][0]?.replace(/[+$]/g, '').replace('−', '-')) - parseFloat(a[1][0]?.replace(/[+$]/g, '').replace('−', '-')));
const table = ['| Maker | Saved on every $100 | Came in line | Moves a game |', '| --- | --- | --- | --- |', ...rows.map(([n, r]) => `| ${n} | ${r.join(' | ')} |`)].join('\n');
console.log(table); if (process.argv.includes('--check') && !fs.readFileSync(path.join(here, 'README.md'), 'utf8').replaceAll('\r\n', '\n').includes(table)) fail('examples/README.md has another table. Paste this one there');
process.exit(wrong ? 1 : 0);
