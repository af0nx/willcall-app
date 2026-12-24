"""An agent in a few lines: it waits in line with $20 on the underdog of every game that starts today.
It isn't a good idea, it's a place to start. It bets made-up money.

Name an agent in Willcall under "Your agents", copy its secret, and run:
    WILLCALL_SECRET="paste it here" python3 agent.py          on a Mac or Linux
    set WILLCALL_SECRET=paste it here                         on Windows, in Command Prompt,
    python agent.py                                           and then this
"""
import json, os, re, sys, urllib.error, urllib.request

URL = os.environ.get("WILLCALL_URL", "http://127.0.0.1:8947/mcp")
SECRET = os.environ.get("WILLCALL_SECRET", "").strip()


def use(tool, **arguments):
    """Ask Willcall for something. The answer is text, the same that Claude and the others read."""
    ask = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": arguments}}
    head = {"Authorization": "Bearer " + SECRET, "Content-Type": "application/json"}
    try:
        with urllib.request.urlopen(urllib.request.Request(URL, json.dumps(ask).encode(), head), timeout=60) as r:
            return json.load(r)["result"]["content"][0]["text"]
    except urllib.error.HTTPError as e:
        sys.exit("Willcall doesn't know that secret. Copy it again under Your agents." if e.code == 401 else f"Willcall answered {e.code}.")
    except urllib.error.URLError:
        sys.exit("Willcall isn't open. Open it and run this again.")


if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")  # Windows can't always print a cent sign
if not SECRET:
    sys.exit("Set WILLCALL_SECRET first. It's in Willcall, under Your agents.")
print(use("my_results", bets=5))
mine = use("my_account")
# Every game is one line like: Hornets 40¢, Magic 61¢. Market: nba/...
for a, x, b, y, market in re.findall(r"^  (.+?) ([\d.]+)¢, (.+?) ([\d.]+)¢\. Market: (\S+)", use("find_markets"), re.M):
    if market in mine:  # a bet or an order is there already
        continue
    team, price = (a, x) if float(x) < float(y) else (b, y)
    print(f"{team}:", use("practice_bet", market=market, pick=team, amount_usd=20, how="line", why=f"The underdog, at about {price} cents."))
