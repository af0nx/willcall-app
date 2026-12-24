// The lab against makers that work, and makers that are broken on purpose. Everything stays on this computer.
// Usage: cargo build && node tests/lab.mjs
import { execFile } from 'node:child_process'; import http from 'node:http';
const BIN = process.env.BIN || 'target/debug/willcall', T0 = Date.now(); let ok = 0, bad = 0;
const is = (w, c, x) => { c ? ok++ : bad++; if (!c || process.env.ALL) console.log(`${c ? 'ok  ' : 'FAIL'} ${w}${c ? '' : ' -> ' + String(typeof x === 'string' ? x : JSON.stringify(x)).slice(0, 3000)}`); };
const lab = (...a) => new Promise((r) => { const t = Date.now(); execFile(BIN, ['try-maker', ...a], (e, out, err) => r({ s: e ? e.code : 0, out, err, t: Date.now() - t })); });
/** A maker made of one function. `say(q, n)` gives the answer, or does what it wants with the reply. */
async function maker(say, f) {
  let n = 0; const asked = [], srv = http.createServer(async (q, r) => { let t = ''; for await (const x of q) t += x; t = JSON.parse(t); asked.push(t); const a = await say(t, n++, r, srv); if (!r.writableEnded && !r.destroyed) r.end(typeof a === 'string' ? a : JSON.stringify(a)); });
  await new Promise((r) => srv.listen(0, '127.0.0.1', r)); try { await f(`http://127.0.0.1:${srv.address().port}/`, asked); } finally { srv.closeAllConnections(); srv.close(); }
}
const best = (q) => q.book.bids[0][0], few = ['--games', '40'];
/** A run in which no answer was late. The computers that test this stop for seconds now and then, and a late answer is honestly another result. */
const steady = async (url) => { let r; for (let i = 0; i < 4; i++) { r = await lab(url, ...few); if (!/took more than 2 seconds/.test(r.out + r.err)) break; } return r; };
const stories = {
  good: () => maker((q) => (q.order.price === null ? { price: best(q) } : {}), async (url, asked) => {
    const a = await steady(url), b = await steady(url), still = await lab('still', ...few), row = (t, w) => t.split('\n').find((l) => l.startsWith(`  ${w} `))?.slice(24);
    is('it gives a result', a.s === 0 && /40 made-up games, seed 1/.test(a.out) && /Better, or lucky\?/.test(a.out) && /The worst games/.test(a.out), a); is('the same seed says the same twice', a.out === b.out && a.out.length > 500, [a.out, b.out]); is('over HTTP or inside the app, the same idea gets the same result', row(a.out, 'your maker') === row(still.out, 'staying still'), [a.out, still.out]);
    is('and the other seeds are other games', (await lab(url, ...few, '--seed', '2')).out !== a.out); is('buying right away saves nothing', /buying right away\s+\$0\s+0%\s+0\.0/.test(a.out), a.out);
    is('it’s asked what the app asks', asked.slice(1).every((q) => Object.keys(q).join() === 'book,market,now,order,v' && Object.keys(q.order).join() === 'ahead,ends,id,left,max,moves,price,shares,since' && q.book.asks[0][0] > best(q)), asked[1]); is('and nothing about anyone', !/cash|key|10000/.test(JSON.stringify(asked[1])));
    const n = +a.out.match(/--game (\d+)/)[1], g = await lab(url, '--game', String(n)); is('one game, step by step', g.s === 0 && /waits at \d+¢, with [\d,]+ shares/.test(g.out) && g.out.includes(a.out.match(/The worst games\n.*?([−+]\$[\d.]+) on every/)[1]), [a.out, g]);
  }),
  slow: () => maker(() => new Promise((r) => setTimeout(() => r({}), 2600).unref()), async (url) => { const r = await lab(url, ...few); is('slow: it says how long it has', r.s === 1 && /took more than 2 seconds/.test(r.err) && /What to do\s+It has 2 seconds/.test(r.err) && r.t < 8000, r); }),
  crash: () => maker((q, n, r, srv) => { if (n === 30) { srv.close(); srv.closeAllConnections(); r.destroy(); return; } return { price: best(q) }; }, async (url) => { const r = await lab(url, ...few); is('crashed in the middle: it stops and says where', r.s === 1 && /5 answers in a row we can’t use, so we stopped in game \d+/.test(r.err) && /We sent\s+\{"book"/.test(r.err) && /Is it running\?/.test(r.err) && r.t < 8000, r); }),
  nonsense: () => maker((q) => ({ price: Math.round(best(q) * 100) }), async (url) => { const r = await lab(url, ...few); is('nonsense: what we sent, what it said and what to say', r.s === 1 && /We sent\s+\{.*"max":/.test(r.err) && /It answered\s+\{"price":39\}/.test(r.err) && /39¢ is 0\.39/.test(r.err), r); }),
  sometimes: () => maker((q, n) => (n % 9 === 8 ? 'oops' : { price: best(q) }), async (url) => { const r = await lab(url, ...few); is('nonsense now and then: a result, and what to fix', r.s === 0 && /\d+ answers made no sense, and the order stayed where it was/.test(r.out) && /It answered\s+oops/.test(r.out) && /Expected one of these/.test(r.out), r); }),
  over: () => maker(() => ({ price: .99 }), async (url) => { const r = await lab(url, ...few), n = r.out.match(/--game (\d+)/)?.[1]; is('over the most: it says so', r.s === 0 && /It went over the most \d+ times/.test(r.out) && /it answered \{"price":0\.99\}/.test(r.out), r); const g = await lab(url, '--game', n), most = +g.out.match(/for ([\d.]+)¢ at most/)[1]; is('and it never waits there', [...g.out.matchAll(/waits at ([\d.]+)¢/g)].every((m) => +m[1] <= most) && /over the most, which is/.test(g.out), g); }),
  restless: () => maker((q, n) => ({ price: +(best(q) - .01 * (n % 2)).toFixed(2) }), async (url) => { const r = await lab(url, ...few); is('moves all the time: it says what that costs', r.s === 0 && /It moves too often: it stays \d+ seconds/.test(r.out) && /In [1-9]\d* of them, a place it gave up would have filled first/.test(r.out), r); }),
  silent: () => maker(() => ({}), async (url) => { const r = await lab(url, ...few); is('never a first price: it’s the same as buying right away', r.s === 0 && /In 40 games its first answer had no price/.test(r.out) && /your maker\s+\$0 ± 0\.00/.test(r.out), r); }),
  doors: async () => { let r = await lab('https://example.com/maker'); is('only makers on this computer', r.s === 1 && /on this computer|starts with https/.test(r.err), r); r = await lab('http://127.0.0.1:1/'); is('nobody there', r.s === 1 && /nothing answers/.test(r.err) && /Is it running\?/.test(r.err), r); r = await lab(); is('no address: how to use it', r.s === 1 && /willcall try-maker http:\/\/localhost:9000/.test(r.err), r); },
};
await Promise.all(Object.entries(stories).map(([n, f]) => f().catch((x) => is(n, false, x.stack))));
console.log(`${ok} right, ${bad} wrong, ${((Date.now() - T0) / 1000).toFixed(0)} s`); process.exit(bad ? 1 : 0);
