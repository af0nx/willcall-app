# Climb when time runs out: be patient at first, and pay up to a step under the sellers at the end.
#
# Whatever doesn’t come in line is bought at the start, with the fee. The fee on a 40¢ share is about 1.7¢, so near the end
# it’s worth paying a cent more to be first in line. Before that, it keeps its place and only goes up when the best buyer does.
#
#     python3 examples/hurry.py            and in another terminal:   willcall try-maker http://localhost:9000
import json, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

HURRY = 10 * 60_000  # the last 10 minutes, in milliseconds

def answer(q):
    book, order, step = q["book"], q["order"], q["market"]["tick"]
    prices = [book["bids"][0][0]] if book["bids"] else []
    if order["price"] is not None:
        prices.append(order["price"])  # never back down
    if book["asks"] and order["ends"] - q["now"] < HURRY:
        prices.append(book["asks"][0][0] - step)
    if not prices:
        return {}
    return {"price": round(min(max(prices), order["max"]), 4)}

class Maker(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.dumps(answer(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a): pass  # one line for every question is too many

if __name__ == "__main__":
    HTTPServer(("127.0.0.1", int(sys.argv[1]) if len(sys.argv) > 1 else 9000), Maker).serve_forever()
