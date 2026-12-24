# Learn from its own past: try a few ways to wait, and use the one that has worked best.
#
# A maker isn’t told how an order ended, but it can work it out. If the questions stop before the order’s time is up, it was
# filled at the last price. If they go on until the end, the rest was bought from the sellers, with the fee. Here each way is a
# number of minutes: that long before the end, it goes up to a step under the sellers. 0 is never.
# It forgets everything when you stop it, so start it again before you compare two runs.
#
#     python3 examples/learner.py            and in another terminal:   willcall try-maker http://localhost:9000
import json, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

WAYS = [0, 5, 15, 30, 60]
tries, saved = [0] * len(WAYS), [0.0] * len(WAYS)  # orders so far with each way, and what they saved in all
orders = {}  # the ones still waiting

def learn(now):
    for key, o in list(orders.items()):
        if now - o["seen"] < 60_000:
            continue  # we’re asked every few seconds, so after a minute it’s over
        filled = o["ends"] - o["seen"] > 40_000
        tries[o["way"]] += 1
        saved[o["way"]] += (o["first"] - (o["price"] if filled else o["now"])) / o["first"]
        del orders[key]

def choose():
    for way in range(len(WAYS)):
        if tries[way] < 10:
            return way  # not enough to judge it
    return max(range(len(WAYS)), key=lambda way: saved[way] / tries[way])

def answer(q):
    learn(q["now"])
    book, order = q["book"], q["order"]
    if not book["bids"] or not book["asks"]:
        return {}
    ask = book["asks"][0][0]
    cost = ask + q["market"]["fee"] * ask * (1 - ask)  # a share right away
    o = orders.setdefault(order["id"], {"way": choose(), "first": cost, "ends": order["ends"]})
    price = max(book["bids"][0][0], order["price"] or 0)
    if order["ends"] - q["now"] < WAYS[o["way"]] * 60_000:
        price = max(price, ask - q["market"]["tick"])
    price = round(min(price, order["max"]), 4)
    o.update(seen=q["now"], price=price, now=cost)
    return {"price": price}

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
