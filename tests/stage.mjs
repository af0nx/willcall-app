// The app on a made-up exchange, to look at and to play with. Prices move every second and games start and end. Nothing leaves this computer.
// Usage: node tests/stage.mjs          practice money
//        node tests/stage.mjs --real   a made-up real account. Its key is printed here and only works here
import { spawn, spawnSync } from 'node:child_process'; import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
import { exchange } from './pretend_exchange.mjs';
const real = process.argv.includes('--real'), MIN = 6e4, dir = fs.mkdtempSync(path.join(os.tmpdir(), 'willcall-stage-')), EXCHANGE = 18956, PORT = 18957;
if (spawnSync('cargo', ['build', '--features', 'rehearsal', '--target-dir', 'target/rehearsal'], { stdio: 'inherit' }).status) process.exit(1);
const X = await exchange({ port: EXCHANGE }), a = X.account(500), games = [];
for (const [lg, away, home, min, p] of [['nba', 'Hornets', 'Magic', 90, .39], ['nba', 'Rockets', 'Jazz', 150, .62], ['nba', 'Bulls', 'Heat', 2, .5], ['nhl', 'Rangers', 'Devils', 60, .46], ['nfl', 'Bears', 'Packers', 200, .31]]) { const slug = `${lg}-${away}-${home}`.toLowerCase(); X.game(lg, slug, away, home, Date.now() + min * MIN, [[p, 800]], [[+(p + .01).toFixed(2), 800]]); games.push({ slug: 'aec-' + slug, p, start: Date.now() + min * MIN, score: [0, 0], part: lg === 'nhl' ? 'P' : 'Q' }); }
const c = (x) => Math.min(.95, Math.max(.05, Math.round(x * 100) / 100)), n = (k) => Math.ceil(Math.random() * k);
// Every second, in one of the games: someone sells, someone buys, or the price takes a step. A game lasts five minutes.
const crowd = (g) => X.crowd(g.slug, [0, 1, 2].map((i) => [c(c(g.p) - i / 100), n(900)]), [1, 2, 3].map((i) => [c(c(g.p) + i / 100), n(900)]));
// Someone scores every few seconds, and four quarters go by in those five minutes.
const play = (g) => { const t = 4 * (Date.now() - g.start) / (5 * MIN), q = Math.min(3, Math.floor(t)), left = Math.max(0, 720 * (1 - t + q)); if (Math.random() < .5) g.score[n(2) - 1] += g.part === 'P' ? +(Math.random() < .05) : n(3); X.play(g.slug.slice(4), g.score.join('-'), g.part + (q + 1), `${Math.floor(left / 60)}:${String(Math.floor(left % 60)).padStart(2, '0')}`, t >= 4); };
const tick = setInterval(() => { for (const g of games) if (!g.done && Date.now() > g.start) play(g); for (const f of X.faults.splice(0)) console.log('The exchange saw something wrong:', f); const g = games[n(games.length) - 1]; if (g.done) return;
  if (Date.now() > g.start + 5.3 * MIN) { g.done = true; X.settle(g.slug, g.score[0] > g.score[1] ? 1 : 0); return; }
  const k = Math.random(); if (k < .4) X.trade(g.slug, 'sell', c(g.p), n(400)); else if (k < .75) X.trade(g.slug, 'buy', c(g.p + .01), n(400)); else { g.p = c(g.p + (Math.random() < .5 ? -.01 : .01)); crowd(g); } }, 1000);
const app = spawn('target/rehearsal/debug/willcall', real ? [] : ['--practice'], { env: { ...process.env, EXCHANGE: `http://127.0.0.1:${EXCHANGE}`, PACE: '1', PORT: String(PORT), FOLDER: dir }, stdio: ['ignore', 'pipe', 'inherit'] });
app.stdout.once('data', (d) => { console.log(`\nOpen this in your browser:\n  ${String(d).trim()}\n${real ? `\nA made-up key, for step 4:\n  Key ID      ${a.id}\n  Secret Key  ${a.secret}\n` : ''}\nCtrl+C ends it and deletes everything.\n`); });
const end = () => { clearInterval(tick); app.kill(); X.close(); setTimeout(() => { fs.rmSync(dir, { recursive: true, force: true }); process.exit(); }, 300); }; process.on('SIGINT', end); process.on('SIGTERM', end); app.once('exit', end);
