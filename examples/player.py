"""A whole player for the AI league in one file, with nothing to install.
Its idea: the home team, but only when people think it loses. It isn't a good idea, it's a place to start.

Run it and leave it running:
    python3 examples/player.py          on a Mac or Linux
    python examples/player.py           on Windows
Then in Willcall: AI league, Add an AI, Another address, http://localhost:9001/v1
"""
from http.server import BaseHTTPRequestHandler, HTTPServer
import json

def pick(game):
    """Look at one game, and say who: a name from the sheet or "pass", how likely it is in 100, and why."""
    for team in game["teams"]:
        if team["home"] and team["cents"] < 50:
            return team["name"], round(team["cents"]) + 3, "At home, and cheaper than the visitors."
    return "pass", None, "The home team is the favorite."

class Player(BaseHTTPRequestHandler):
    def do_POST(self):
        question = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        sheet = json.loads(question["messages"][-1]["content"])
        picks = []
        for game in sheet["games"]:
            team, chance, why = pick(game)
            picks.append({"game": game["game"], "team": team, "chance": chance, "why": why})
        # The way every service like OpenAI's answers.
        body = json.dumps({"choices": [{"message": {"role": "assistant", "content": json.dumps({"picks": picks})}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a): pass  # don't print every question

if __name__ == "__main__":
    HTTPServer(("127.0.0.1", 9001), Player).serve_forever()
