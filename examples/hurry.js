// Climb when time runs out: be patient at first, and pay up to a step under the sellers at the end.
//
// Whatever doesn’t come in line is bought at the start, with the fee. The fee on a 40¢ share is about 1.7¢, so near the end
// it’s worth paying a cent more to be first in line. Before that, it keeps its place and only goes up when the best buyer does.
//
//     node examples/hurry.js            and in another terminal:   willcall try-maker http://localhost:9000
const http = require('node:http');

const HURRY = 10 * 60_000; // the last 10 minutes, in milliseconds

function answer(q) {
  const { book, order } = q, prices = book.bids.length ? [book.bids[0][0]] : [];
  if (order.price !== null) prices.push(order.price); // never back down
  if (book.asks.length && order.ends - q.now < HURRY) prices.push(book.asks[0][0] - q.market.tick);
  if (!prices.length) return {};
  return { price: Number(Math.min(Math.max(...prices), order.max).toFixed(4)) };
}

http.createServer(async (ask, reply) => {
  let text = '';
  for await (const part of ask) text += part;
  reply.end(JSON.stringify(answer(JSON.parse(text))));
}).listen(Number(process.argv[2] ?? 9000), '127.0.0.1');
