# Makers

A maker decides at which price an order waits in line, and when to move it. Willcall comes with one, and you can plug in your own, in any language. In this version makers only work with practice money.

You can write one and see how it does in a few minutes. You need Willcall ([how to get it](../README.md#get-it)) and Python or Node.

## Your first maker

Save this as `maker.py`. It’s also in [`examples/maker.py`](../examples/maker.py), and there’s nothing to install.

```python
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
```

**1. Start it**, and leave it running:

    python3 maker.py

**2. Try it in the lab.** In another terminal, from the folder where you built Willcall:

    target/release/willcall try-maker http://localhost:9000

It plays 300 made-up games in seconds and says what your maker saved, and if it’s any better than the one that comes with Willcall.

**3. Change something, and do both again.** Stop it with Ctrl+C first: a running maker doesn’t see your changes.

**4. Let it wait for you.** Open Willcall, go to **Makers**, write `http://localhost:9000` and press **Use this maker**. Then choose **Let a maker wait** when you buy.

More to start from, in Python and JavaScript, each with one idea and its result: [`examples`](../examples).

## The lab

    willcall try-maker http://localhost:9000             your maker, on 300 made-up games
    willcall try-maker app                               the maker that comes with Willcall
    willcall try-maker still                             joins the best buyer and never moves
    willcall try-maker now                               buys right away

      --games 1000    play more games, up to 20,000
      --seed 2        play other games. The same seed always gives the same ones
      --game 57       show game 57 step by step

It works without the internet. It reads no real price, touches none of your orders, and only talks to a maker on this computer. On Windows, a release build needs `| more` at the end to show anything.

### What it says

This is the maker above:

    300 made-up games, seed 1. 75,260 shares wanted, and whatever didn’t come in line was bought at the start, with the fee.

                               saved on every $100  came in line    moves a game
      your maker                     +$3.78 ± 0.56           81%             0.3
      the app’s own maker            +$3.53 ± 0.58           77%             0.6
      staying still                  +$2.15 ± 0.73           52%             0.0
      buying right away                         $0            0%             0.0

    Filled: everything in 238 games, some in 10, nothing in 52. That’s 81% of the shares.
    Lost its place: it moved in 77 games, to the back of the line each time. In 0 of them, a place it gave up would have filled first.

    Better, or lucky?
      Your maker or the app’s own maker? Can’t tell. The difference is $0.25 on every $100 over the same 300 games, and luck alone does that: it could be anything from −$0.02 to $0.52. If it’s real, about 700 games would show it.
      Your maker is better than staying still here, and it isn’t just luck: $1.63 more saved on every $100, over the same 300 games. The real difference is probably from $1.08 to $2.18.
      Your maker is better than buying right away here, and it isn’t just luck: $3.78 more saved on every $100, over the same 300 games. The real difference is probably from $3.22 to $4.34.
      Every version you try gets another chance to be lucky. Before you believe the best one, try it on games it hasn’t seen, with another --seed.

    The worst games
      game 181    −$34.07 on every $100. A share cost 24.2¢ right away and 32.5¢ this way. Nothing came in line.
      game 131    −$28.94 on every $100. A share cost 28.4¢ right away and 36.6¢ this way. Nothing came in line.
      game 56     −$11.82 on every $100. A share cost 42.7¢ right away and 47.7¢ this way. Nothing came in line.
      See one step by step: willcall try-maker http://localhost:9000 --seed 1 --game 181

- **Saved on every $100**: against buying everything right away, with the fee. Whatever didn’t come in line is bought at the start of the game at the price it has then, with the fee. So a maker can’t look good by filling only when it’s easy.
- **±**: how far off luck can easily put that number. Fewer games, more luck.
- **Lost its place**: every move goes to the back of the line. The lab keeps watching the places your maker gave up, and says in how many games one of them would have filled first.
- **Better, or lucky?** Every maker plays the very same games, so we compare them game by game. If luck alone could make that difference, it says it can’t tell.
- **The worst games**: read one with `--game`. It’s the fastest way to find out what your maker does wrong.

Try ten versions and the best one probably got lucky. Keep a seed you never look at, and use it once, at the end.

### How the games are made

Every game has a real worth for a share that nobody sees. It moves a little all the time, as likely up as down. In about one game of four there’s news, and it jumps 2 to 8 cents.

- Buyers and sellers come to prices that make sense for that worth, and leave the others, a little late. That’s how lines grow, shrink and move.
- People who trade right away know a bit more than the line does. More of them sell when the price is about to fall. So when your order fills, that’s often bad news, like in real life.
- Some games are quiet and some are busy: from 20 to 4,000 shares a minute, with 10 to 200 minutes of trading in line at each price. In half of the games there’s usually 1¢ between buyers and sellers, and more in the others.
- Orders are $25 to $250, come 15 to 60 minutes before the start, and can pay up to the lowest price for sale, or 1¢ or 2¢ more.
- Your maker sees a copy of the line that’s up to 30 seconds old, like the real one.

The order goes through the same code as in your practice account, with [the same rules](HOW.md#how-practice-decides-who-gets-filled-and-where-it-flatters-you) for who gets filled. The app asks your maker every 5 seconds. The lab only asks when there’s something new to see, and until then the last answer stands.

It’s all in [`src/lab.rs`](../src/lab.rs). We wrote these numbers by hand. They don’t come from Polymarket’s data, which nobody may pass on.

### What it can’t tell you

- **How much you’ll save for real.** The dollars depend on how we made the games. What you can use is which of two makers does better, and why.
- **What others do about it.** Nobody here reacts to your order. For real, people step in front of you. So the lab is too kind to makers that jump one step ahead of everyone.
- **Anything about a sport, a team or a time of day.** Every game here is made the same way.
- **What happens after the start.** Orders only wait until then.

A maker that does badly here is probably bad. One that does well has earned some practice money: use it on real games in **Practice** next.

## What it’s asked

A `POST` with one JSON object. This is a real one from the lab, for an order that’s in line, with most of the line cut:

    {
      "v": 1,
      "now": 1798131683000,
      "market": { "id": "lab-1", "title": "Mules at Drifters", "pick": "Mules",
                  "league": "nba", "start": 1798134774000, "tick": 0.01, "fee": 0.0695 },
      "book":   { "bids": [[0.64, 11710], [0.63, 36963]], "asks": [[0.66, 38310], [0.67, 67492]],
                  "last": 0.66, "traded": 136682, "at": 1798131683000 },
      "order":  { "id": "lab-1", "shares": 384, "left": 384, "max": 0.65, "price": 0.63,
                  "since": 1798131600000, "ahead": 43348, "moves": 0, "ends": 1798134774000 }
    }

It wants 384 shares and waits at 63¢. Someone already pays 64¢, and the start is 51 minutes away.

| Name | What it is |
| --- | --- |
| `now`, `start`, `since`, `ends` | Milliseconds since 1970. `ends` is when the order leaves the line by itself |
| `market.tick` | The price step. A price between two steps goes down to the lower one |
| `market.fee` | Buying right away costs `fee × price × (1 − price)` more for each share. Waiting has no fee |
| `book.bids`, `book.asks` | `[price, shares]`, best first, 20 at most. Your own order isn’t in them |
| `book.last`, `book.traded` | The last price, and the shares ever traded in this market |
| `book.at` | When Polymarket made this copy of the line. It makes a new one every 30 seconds, so you often get the same one again |
| `order.shares`, `order.left` | How many shares they want, and how many are still missing |
| `order.max` | The most the customer agreed to pay for a share |
| `order.price`, `order.since` | Where it waits now, and since when. `null` before it’s in line |
| `order.ahead` | Others’ shares at that price or better. Some of them may be behind you |
| `order.moves` | How many times it has moved |

Every price is for one share of the side being bought, from 0.01 to 0.99. If the pick is the Magic, the prices are the Magic’s.

`v` goes up if something here changes its meaning. New names can appear without that, so ignore the ones you don’t know.

## What it answers

| Answer | What happens |
| --- | --- |
| `{"price": 0.40}` | The order waits at 40¢ |
| `{}` | It stays where it is |
| `{"leave": true}` | It leaves the line. The lab buys the rest right away; the app doesn’t buy it for you |

- The first answer for an order needs a price. Without one, nothing is sent.
- You have 2 seconds. When there’s no answer, or one that makes no sense, the order stays where it is and the page says why.
- An order moves at most once every 10 seconds, and each time it goes to the **back of the line** at the new price. Saying the price it already has isn’t a move.
- Whatever you answer, the price is never over `max`, and never so high that it would buy right away.

You can ask your maker yourself, too:

    curl -d '{"v":1,"now":0,"market":{"tick":0.01,"fee":0.0695},"book":{"bids":[[0.39,500]],"asks":[[0.41,300]]},"order":{"id":"a","max":0.41,"price":null,"ends":3600000}}' http://localhost:9000

## Common mistakes

| What you see | What it is |
| --- | --- |
| `nothing answers at its address` | It isn’t running, or it uses another port |
| `it answered with status 500`, or it stops in the middle | Your code crashed. Usually `price` was `null`, because the order wasn’t in line yet, or a list was empty |
| `its price isn’t a number from 0.01 to 0.99` | You wrote 39 for 39¢. It’s 0.39, without quotes |
| `its answer isn’t a JSON object` | You answered `0.39` and not `{"price": 0.39}` |
| It moves too often | You always answer the newest price. Ask if what you get is worth the place you give up |
| Prices like 0.41000000000000003 | Fine here, we put them on the market’s steps. Round before you compare them with `==` |
| Another result with the same seed | Your maker remembers the last run, or uses random numbers. Start it again, and give the random numbers a fixed seed |

One maker gets the questions for all your orders. If it remembers things, keep them by `order.id`.

## What it never gets

The customer’s name, balance, other bets or key. A maker names a price, and sending the order is Willcall’s job.

In the app, the address can be on your own computer (`http` or `https`), or anywhere else with `https`. Then whoever runs it sees which markets you want, how much and up to what price. Willcall doesn’t follow redirects.

## Share yours

Good ones belong in [`examples`](../examples), where everyone can start from them.

1. Put it there as one file, in Python or JavaScript, with nothing to install. It takes its port as the first argument, like the others do.
2. Say its one idea in the comments at the top, in plain words, and its weak spot too.
3. Run `node examples/table.mjs`. It tries every maker in the folder and prints the table for [`examples/README.md`](../examples/README.md). Paste it there.
4. Open a pull request with what the lab says about yours on a seed you didn’t use while making it: `--seed 77 --games 1000`, for example. “Can’t tell from the app’s own maker” is a fine result if the idea is new.

If yours beats the one that comes with Willcall, we’d like to make it the one that comes with Willcall.
