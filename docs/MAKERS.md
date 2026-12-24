# Makers

A maker decides at which price an order waits, and moves it while the market moves. Willcall comes with one, and you can plug in your own. In this version makers only work with practice money.

The one that comes with Willcall waits where the best buyer waits, goes up when they do, and never comes back down. It’s a few lines in [`src/makers.rs`](../src/makers.rs). Yours can probably do better.

## Make one

A maker is a program that answers `POST` requests over HTTP, in any language. [`examples/maker.py`](../examples/maker.py) is a whole one, with nothing to install:

    python3 examples/maker.py

Open **Makers** in Willcall, write `http://localhost:9000` and press **Use this maker**. Willcall asks it about a made-up game first. If the answer makes no sense, nothing changes.

The address can be on your own computer (`http` or `https`), or anywhere else with `https`. Willcall doesn’t follow redirects.

## What it’s asked

One JSON object, about every 5 seconds for each order that waits:

    {
      "v": 1,
      "now": 1798045200000,
      "market": { "id": "aec-nba-cha-orl-2026-12-23", "title": "Hornets at Magic", "pick": "Hornets",
                  "league": "nba", "start": 1798070400000, "tick": 0.01, "fee": 0.0695 },
      "book":   { "bids": [[0.39, 500], [0.38, 900]], "asks": [[0.41, 300], [0.42, 1000]],
                  "last": 0.40, "traded": 120000, "at": 1798045184000 },
      "order":  { "id": "3f9c…", "shares": 50, "left": 50, "max": 0.41, "price": 0.39,
                  "since": 1798045100000, "ahead": 500, "moves": 0, "ends": 1798070400000 }
    }

| Name | What it is |
| --- | --- |
| `now`, `start`, `since`, `ends` | Milliseconds since 1970. `ends` is when the order leaves the line by itself |
| `market.tick` | The price step. A price between two steps goes down to the lower one |
| `market.fee` | Buying right away costs `fee × price × (1 − price)` more for each share. Waiting has no fee |
| `book.bids`, `book.asks` | `[price, shares]`, best first, 20 at most. Your own order isn’t in them |
| `book.last`, `book.traded` | The last price, and the shares ever traded in this market |
| `book.at` | When Polymarket made this copy of the book. It makes a new one every 30 seconds, so you often get the same one again |
| `order.max` | The most the customer agreed to pay for a share |
| `order.price`, `order.since` | Where it waits now, and since when. `null` before it’s in line |
| `order.ahead` | Others’ shares at that price or better. Some of them may be behind you |

Every price is for one share of the side being bought, from 0.01 to 0.99. If the pick is the Magic, the prices are the Magic’s.

`v` goes up if something here changes its meaning. New names can appear without that, so ignore the ones you don’t know.

## What it answers

| Answer | What happens |
| --- | --- |
| `{"price": 0.40}` | The order waits at 40¢ |
| `{}` | It stays where it is |
| `{"leave": true}` | It leaves the line |

- The first answer for an order needs a price. Without one, nothing is sent.
- You have 2 seconds. When there’s no answer, or one that makes no sense, the order stays where it is and the page says why.
- An order moves at most once every 10 seconds. Each move goes to the **back of the line** at the new price, so moving costs you your place.
- Whatever you answer, the price is never over `max`, and never so high that it would buy right away.

## What it never gets

The customer’s name, balance, other bets or key. If your maker isn’t on your own computer, whoever runs it sees which markets you want, how much and up to what price.

## Is it any good?

**Practice** shows how many of the shares you asked for came, and how much less you paid for those than buying right away. Look at both. A maker that only fills when the price is about to drop looks cheap and isn’t.

A few days say little. Compare makers on the same games, and count the orders that never filled as bought at the price they had when the game started.
