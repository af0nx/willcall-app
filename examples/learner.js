// Learn from its own past: try a few ways to wait, and use the one that has worked best.
//
// A maker isn’t told how an order ended, but it can work it out. If the questions stop before the order’s time is up, it was
// filled at the last price. If they go on until the end, the rest was bought from the sellers, with the fee. Here each way is a
// number of minutes: that long before the end, it goes up to a step under the sellers. 0 is never.
// It forgets everything when you stop it, so start it again before you compare two runs.
//
//     node examples/learner.js            and in another terminal:   willcall try-maker http://localhost:9000
const http = require('node:http');

const WAYS = [0, 5, 15, 30, 60];
const tries = WAYS.map(() => 0), saved = WAYS.map(() => 0); // orders so far with each way, and what they saved in all
const orders = new Map(); // the ones still waiting

function learn(now) {
  for (const [key, o] of orders) {
    if (now - o.seen < 60_000) continue; // we’re asked every few seconds, so after a minute it’s over
    const filled = o.ends - o.seen > 40_000;
    tries[o.way] += 1;
    saved[o.way] += (o.first - (filled ? o.price : o.now)) / o.first;
    orders.delete(key);
  }
}

function choose() {
  const short = tries.findIndex((n) => n < 10);
  if (short >= 0) return short; // not enough to judge it
  const each = saved.map((s, way) => s / tries[way]);
  return each.indexOf(Math.max(...each));
}

function answer(q) {
  learn(q.now);
  const { book, order } = q;
  if (!book.bids.length || !book.asks.length) return {};
  const ask = book.asks[0][0], cost = ask + q.market.fee * ask * (1 - ask); // a share right away
  if (!orders.has(order.id)) orders.set(order.id, { way: choose(), first: cost, ends: order.ends });
  const o = orders.get(order.id);
  let price = Math.max(book.bids[0][0], order.price ?? 0);
  if (order.ends - q.now < WAYS[o.way] * 60_000) price = Math.max(price, ask - q.market.tick);
  price = Number(Math.min(price, order.max).toFixed(4));
  Object.assign(o, { seen: q.now, price, now: cost });
  return { price };
}

http.createServer(async (ask, reply) => {
  let text = '';
  for await (const part of ask) text += part;
  reply.end(JSON.stringify(answer(JSON.parse(text))));
}).listen(Number(process.argv[2] ?? 9000), '127.0.0.1');
