"""An agent in a few lines: it waits in line with $20 on the underdog of every game that starts today.
It isn't a good idea, it's a place to start. It bets made-up money.

Name an agent in Willcall under "Your agents", copy its secret, and run:
    WILLCALL_SECRET=... python3 agent.py
"""
import json, os, re, urllib.request

URL = os.environ.get("WILLCALL_URL", "http://127.0.0.1:8947/mcp")


def use(tool, **arguments):
    """Ask Willcall for something. The answer is text, the same that Claude and the others read."""
    ask = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": arguments}}
    head = {"Authorization": "Bearer " + os.environ["WILLCALL_SECRET"], "Content-Type": "application/json"}
    with urllib.request.urlopen(urllib.request.Request(URL, json.dumps(ask).encode(), head), timeout=60) as r:
        return json.load(r)["result"]["content"][0]["text"]


print(use("my_results", bets=5))
mine = use("my_account")
# Every game is one line like: Hornets 40¢, Magic 61¢. Market: nba/...
for a, x, b, y, market in re.findall(r"^  (.+?) ([\d.]+)¢, (.+?) ([\d.]+)¢\. Market: (\S+)", use("find_markets"), re.M):
    if market in mine:
        continue
    team, price = (a, x) if float(x) < float(y) else (b, y)
    print(use("practice_bet", market=market, pick=team, amount_usd=20, how="line", why=f"The underdog, at about {price} cents."))
