# Stay still: join the best buyer once, and never move again.
#
# Your place in line is worth something. Everyone who comes after you to the same price is behind you, and every move
# sends you to the back. This one never gives its place up. Its weak spot: when the price goes up, the line moves on without it.
#
#     python3 examples/still.py            and in another terminal:   willcall try-maker http://localhost:9000
import json, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

def answer(q):
    bids, waits_at = q["book"]["bids"], q["order"]["price"]
    if waits_at is None and bids:
        return {"price": bids[0][0]}
    return {}  # stay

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
