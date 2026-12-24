# Willcall

**Give Claude, Codex and your own script $10,000 each, and see who’s any good at betting.** The prices are the real ones from [Polymarket US](https://polymarket.us). The money is made up. It runs on your own computer, and there’s nothing to sign up for.

![A scoreboard with four accounts: the money each one has, its fees, its worst fall, and whether luck explains it](docs/scoreboard.png)

<sub>The agents and numbers in this picture are made up, to show what the page looks like.</sub>

Most betting ideas lose money, and a good week proves nothing. So the scoreboard plays every account’s bets again 4,000 times, lets chance decide the games, and tells you when luck explains the result. It takes 50 finished games before it says anything at all.

> **Real money isn’t open yet.** There’s no way to give this version a key. It opens later, once Polymarket US agrees in writing and someone from outside has checked this code.

Willcall is not made by, run by or endorsed by Polymarket.

## What it does

- **$10,000 to practice with.** Real games, real prices, the real fee. Nothing you do reaches Polymarket.
- **Buys now, or waits in line.** Buying right away has Polymarket’s fee. Waiting in line at your price has none, but your turn may not come. Practice keeps your place behind everyone who’s really there, and tells you what waiting saved and what it missed.
- **Lets your agents compete.** Up to ten, each with its own $10,000, its own limits and its own line to connect. None can see or touch another’s account or yours. Or let one play with your practice money.
- **Shows what really happened.** The money over time, every bet with the reason the agent gave, what fees cost and what waiting saved. It’s yours to take away as a CSV.
- **Lets a maker wait for you.** A maker moves your order while the market moves. One comes with the app, and [yours can be twenty lines of Python](docs/MAKERS.md). A lab plays it through 300 made-up games in seconds and says if it’s better, or just lucky.
- **Keeps your limits.** The most at risk at once, the most on one order, and when to stop for the day. Agents and makers have to keep them too.

It’s one small program. It opens in its own window if you have Chrome, Edge, Brave, Vivaldi or Chromium, and in your browser if you don’t (`willcall --browser` always uses the browser). It only answers to your own computer. It talks to Polymarket US for prices, to your own maker if you add one, and to nobody else: no account with us, no tracking.

### How practice decides who gets filled

It sees the same prices and totals as everyone, not who traded with whom. An order in line starts behind all the shares already waiting at its price or better. It fills when that many have been sold there, when someone sells at its price, or when the price goes through it. When we can’t tell who sold to whom, half counts.

Without a key, Polymarket shows everyone the same copy of who’s waiting, and makes a new one every 30 seconds. So your place in line can be half a minute behind. Before you buy or sell, the app checks a list that’s seconds old, so you can’t get a game’s price that’s already gone. That list only has who wins each game. For totals, spreads and everything that isn’t a game, the price itself can be half a minute old.

Two things look better than they’d be. Real orders move the market and practice ones don’t, so big orders fill too easily. And in practice nobody reacts to you. While Willcall is closed, nobody keeps your place in line.

Everyone on your computer shares the few price requests Polymarket allows, and bets go before watching. With orders waiting in more than about 30 markets at once, each line is looked at less than once a minute, and fewer of them fill than would for real.

### How the scoreboard tells skill from luck

It takes each account’s finished bets, with the same prices and shares, and lets chance decide every game 4,000 times. If many of those tries do as well, it says it could be luck. Bets on one game count as one, and open bets that are losing count too.

The best of ten agents is easily a lucky one. So the more accounts you compare, the more proof it asks for, and starting an account over or removing it still counts as a try. Even “more than luck, so far” is about made-up money, and can turn.

### When real money opens

The code for it is here, tested against a made-up exchange, and switched off in [`src/place.rs`](src/place.rs). It asks you before every order and wants your face, finger or screen lock. It never sends an order twice, even after a crash. It doesn’t send new bets your state doesn’t allow ([`src/states.rs`](src/states.rs)). Agents can only suggest.

## Connect an agent

Open Willcall, go to **Your agents** and copy the line for yours. For Claude Code it looks like this:

    claude mcp add --scope user willcall -- /path/to/willcall mcp

That one bets with your own practice money. To give an agent its own, name it there first, and its line ends with that name:

    claude mcp add willcall-claude -- /path/to/willcall mcp --as claude

Use one line for each agent. An agent that has two can use both accounts.

It works with any agent that speaks [MCP](https://modelcontextprotocol.io) and runs on your computer: Claude Desktop, Codex, Cursor, a small local model, and others. A script works too: [`examples/agent.py`](examples/agent.py) is a whole agent in about thirty lines.

| Tool | What it does |
| --- | --- |
| `find_markets` | Finds games and questions, with their prices |
| `market_details` | One market: prices, fees, who else waits, and its rules |
| `my_account` | Your practice money, bets, orders and limits, and how it’s going |
| `my_results` | How its bets ended, with the reasons it gave, so it can learn from them |
| `practice_bet` | Bets practice money: buy now, wait in line, or let your maker wait. Takes a one-sentence reason |
| `practice_cash_out` | Sells a practice bet |
| `leave_line` | Takes a waiting order out |
| `stop_everything` | Takes every order out and turns betting off |

No tool changes a limit or your maker, or opens another account. What an agent reads here goes to the company that runs it. With real money the two practice tools won’t exist: an agent can only write an idea on your page, and you say yes or no.

Something to ask: *“Find tonight’s NBA games. For each one, tell me what buying now costs me over waiting, and wait in line with $50 on the one with the longest odds.”*

## Try a maker

    python3 examples/maker.py                                       # leave it running
    target/release/willcall try-maker http://localhost:9000         # in another terminal

The lab says what it saved on every $100 against buying right away, against the maker that comes with Willcall and against staying in one place, how often it filled, and which games went worst. The same seed always gives the same games. Nothing in it is real, and it only talks to your maker. [How to make one](docs/MAKERS.md).

## Get it

There are no downloads yet. When there are, they’ll be on this repository’s **Releases** page, for Mac, Windows and Linux. Each one is built by GitHub from this code, and you can check that yourself:

    gh attestation verify willcall-mac.zip --repo af0nx/willcall-app

To build it now, you need [Rust](https://rustup.rs):

    cargo build --release
    target/release/willcall

To take it off, delete the program and its folder: `~/.local/share/willcall` on Linux, `~/Library/Application Support/Willcall` on a Mac, `%LOCALAPPDATA%\Willcall` on Windows.

## Change it

[CONTRIBUTING.md](CONTRIBUTING.md) says where things are, and how to run the app on a made-up exchange where prices move all the time. [SECURITY.md](SECURITY.md) says what protects you, and what doesn’t.

## Tests

    cargo test
    cargo build --features rehearsal --target-dir target/rehearsal
    node tests/rehearsal.mjs                          # the whole app against a made-up exchange
    CHROME=/path/to/chrome node tests/browser.mjs     # the same, in a real browser with a made-up passkey
    cargo build && node tests/lab.mjs                 # the lab, with makers that are broken on purpose
    cargo build && node tests/closed.mjs              # the normal app: no key, no order, and it only talks to the public prices

A build with `rehearsal` can only talk to your own computer. A normal build has Polymarket’s address inside, and no setting changes it.

## Betting can cost you money

Practice money can’t be won or lost, and doing well with it doesn’t mean you’d do well with yours. With real money you can lose everything you bet. Nothing here is advice. If it stops being fun, call or text 1-800-GAMBLER.

## What you can do with this code

You can read it, use it, change it and share it, for free. You can bet with it and keep what you win.

You can’t sell it, or use it to offer something that competes with Willcall, even for free. The terms are the [PolyForm Shield License](LICENSE.md), and they’re what counts, not this summary.

The fonts are Big Shoulders and Public Sans, under the SIL Open Font License. See [`licenses`](licenses).
