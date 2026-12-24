# Follow the best price: always wait where the best buyer waits, up and down.
#
# The order is never left behind when the price goes up, and never pays more than others do when it goes down.
# Its weak spot: it gives up its place every time, and when the price comes down to you, that’s when it was your turn.
#
#     python3 examples/follow.py            and in another terminal:   willcall try-maker http://localhost:9000
import json, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

def answer(q):
    bids = q["book"]["bids"]
    return {"price": bids[0][0]} if bids else {}  # the price it already waits at counts as staying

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
