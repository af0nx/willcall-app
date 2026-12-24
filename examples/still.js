// Stay still: join the best buyer once, and never move again.
//
// Your place in line is worth something. Everyone who comes after you to the same price is behind you, and every move
// sends you to the back. This one never gives its place up. Its weak spot: when the price goes up, the line moves on without it.
//
//     node examples/still.js            and in another terminal:   willcall try-maker http://localhost:9000
const http = require('node:http');

function answer(q) {
  const bids = q.book.bids, waitsAt = q.order.price;
  if (waitsAt === null && bids.length) return { price: bids[0][0] };
  return {}; // stay
}

http.createServer(async (ask, reply) => {
  let text = '';
  for await (const part of ask) text += part;
  reply.end(JSON.stringify(answer(JSON.parse(text))));
}).listen(Number(process.argv[2] ?? 9000), '127.0.0.1');
