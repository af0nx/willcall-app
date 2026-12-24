from http.server import BaseHTTPRequestHandler, HTTPServer
import json

class Maker(BaseHTTPRequestHandler):
    def do_POST(self):
        q = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        bids, waiting_at = q["book"]["bids"], q["order"]["price"]
        answer = {}  # stay
        if bids and (waiting_at is None or waiting_at < bids[0][0]):
            # One step above the best buyer.
            answer = {"price": round(bids[0][0] + q["market"]["tick"], 4)}
        body = json.dumps(answer).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a): pass  # don’t print every question

HTTPServer(("127.0.0.1", 9000), Maker).serve_forever()
