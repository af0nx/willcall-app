// Follow the best price: always wait where the best buyer waits, up and down.
//
// The order is never left behind when the price goes up, and never pays more than others do when it goes down.
// Its weak spot: it gives up its place every time, and when the price comes down to you, that’s when it was your turn.
//
//     node examples/follow.js            and in another terminal:   willcall try-maker http://localhost:9000
const http = require('node:http');

function answer(q) {
  const bids = q.book.bids;
  return bids.length ? { price: bids[0][0] } : {}; // the price it already waits at counts as staying
}

http.createServer(async (ask, reply) => {
  let text = '';
  for await (const part of ask) text += part;
  reply.end(JSON.stringify(answer(JSON.parse(text))));
}).listen(Number(process.argv[2] ?? 9000), '127.0.0.1');
