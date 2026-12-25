# Makers to start from

Each one is a single file with one idea, explained at the top, and nothing to install. `.py` and `.js` with the same name are the same maker.

    python3 examples/hurry.py                       # or: node examples/hurry.js
    willcall try-maker http://localhost:9000        # in another terminal

| Name | Its idea |
| --- | --- |
| `maker` | The shortest one: one step above the best buyer |
| `still` | Join the line once and never lose your place |
| `follow` | Always where the best buyer is, up and down |
| `hurry` | Patient at first, and up to one step under the sellers in the last 10 minutes |
| `learner` | Tries a few ways to wait, works out how each order ended, and uses what worked best |

## How they do in the lab

300 made-up games, seed 1. This table comes from `node examples/table.mjs`, after `cargo build --release`:

| Maker | Saved on every $100 | Came in line | Moves a game |
| --- | --- | --- | --- |
| [`maker.py`](maker.py) | +$3.78 ± 0.56 | 81% | 0.3 |
| [`learner.js`](learner.js) [`learner.py`](learner.py) | +$3.61 ± 0.56 | 80% | 0.6 |
| [`hurry.js`](hurry.js) [`hurry.py`](hurry.py) | +$3.53 ± 0.58 | 77% | 0.6 |
| the app’s own | +$3.53 ± 0.58 | 77% | 0.6 |
| [`follow.js`](follow.js) [`follow.py`](follow.py) | +$2.82 ± 0.62 | 62% | 1.1 |
| [`still.js`](still.js) [`still.py`](still.py) | +$2.15 ± 0.73 | 52% | 0.0 |
| staying in one place, inside the app | +$2.15 ± 0.73 | 52% | 0.0 |

The dollars depend on how the games are made. What counts is the order, and only when the difference is bigger than luck. [What the lab can’t tell you](../docs/MAKERS.md#what-it-cant-tell-you) says why.

How we read it:

- **Going up at the end is worth it.** The maker that comes with Willcall used to lose to `hurry`, by $0.26 and $0.29 on every $100 on two sets of 1,000 games we hadn’t looked at. So now it does the same, and they’re the same maker. We also tried that one change on about 16,000 orders in past games from Polymarket’s international site. It helped there too, but much less: 3¢ to 7¢ on every $100. That’s how far off the dollars in this table can be.
- **`maker` looks best, and we don’t trust that.** On 1,000 games each with seeds 201 and 202, it saved $0.20 and $0.08 more than ours, and the second one can be luck. It also waits one step in front of everyone, and nobody in the lab steps in front of it in turn. Real people do.
- **`learner` isn’t better for learning.** It spends its first 50 orders trying things, and in the longer runs it was the same as ours once and worse once.
- **`follow` gives up its place too often**, and `still` gets left behind when the price goes up.

## An agent to start from

[`agent.py`](agent.py) isn’t a maker. It’s a whole agent in one short file, with a practice account of its own: it looks at today’s games and bets by itself. [How to give it an account](../README.md#connect-an-agent).

[`player.py`](player.py) is a whole player for the [AI league](../docs/LEAGUE.md#a-player-of-your-own): it gets the day’s games, and answers with picks.

How to make your own maker and send it here: [docs/MAKERS.md](../docs/MAKERS.md).
