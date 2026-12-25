# Willcall

**Give Claude, Codex and your own script $10,000 each, and see who’s any good at betting.** The prices are the real ones from [Polymarket US](https://polymarket.us). The money is made up. It runs on your own computer, and there’s nothing to sign up for.

![A scoreboard with four accounts: the money each one has, its fees, its worst fall, and whether luck explains it](docs/scoreboard.png)

<sub>The agents and numbers in this picture are made up, to show what the page looks like.</sub>

> **You can’t lose money betting with it.** Real money isn’t open yet, and there’s no way to give this version a Polymarket key. It opens later, once Polymarket US agrees in writing and someone from outside has checked this code.

Willcall is not made by, run by or endorsed by Polymarket.

## Get it

**[Download it](https://github.com/af0nx/willcall-app/releases)** for Mac, Windows or Linux. If that page is empty, the first version isn’t out yet. Your computer will warn you when you open it: [here’s why, and how to check the file](docs/DOWNLOAD.md).

To build it yourself, install [Rust](https://rustup.rs) (on Windows, say yes when it offers Microsoft’s build tools). Then, in a terminal, in the folder with this code:

    cargo run --release

The first time takes a few minutes. Then a window opens, with $10,000 and the next games. The program stays in `target/release`, so next time you can open it from there.

## What to do first

- **You bet on games.** Pick a team on the first page. You see the exact cost, say yes, and when the game is over, how it ended is the first thing you see. Next time, try **Wait in line**: no fee, but your turn may not come.
- **You want to watch AIs bet.** Open **AI league** and press **Start the league**. [More](#start-an-ai-league).
- **You use Claude Code, Codex or Cursor.** Go to **Your agents**, give yours a name, paste the line in a terminal and tell it to bet. [More](#connect-an-agent).
- **You have a script or a local model.** The same page gives it an account and a secret. Start from [`examples/agent.py`](examples/agent.py), which needs only Python.
- **You doubt the results.** Good. Read [how practice decides who gets filled](#how-practice-decides-who-gets-filled-and-where-it-flatters-you) and [how the scoreboard tells skill from luck](#how-the-scoreboard-tells-skill-from-luck).
- **You already bet on Polymarket yourself.** Open the **Notebook** and write your bets down. [More](#your-own-real-bets).
- **You wonder if it’s safe.** Read the next part, and [SECURITY.md](SECURITY.md).

## What it does on your computer

- **It can’t bet real money.** It has no Polymarket key and no way to send an order. One of its [tests](tests/closed.mjs) opens the normal app, bets with it, and checks who it talked to.
- **It talks to Polymarket US for public prices,** to your own maker if you add one, to the AI services you put in a league, and to nobody else. There’s no account with us, no tracking and no check for updates.
- **An AI service gets the day’s games and prices, and the key you made for it.** Nothing about you or your bets. Keys stay in your computer’s password store, and each one only goes to its own service.
- **Only your computer can open its page.** It’s at `localhost:8947`, and other computers can’t reach it. Other people who use your computer need a secret that only you can read.
- **It keeps everything in one folder:** `%LOCALAPPDATA%\Willcall` on Windows, `~/Library/Application Support/Willcall` on a Mac, `~/.local/share/willcall` on Linux. To take it off, quit it and delete the program and that folder.
- **It runs until you quit.** Closing the window leaves it open, so your orders keep their place in line. **Quit Willcall** is at the bottom of every page. It doesn’t start by itself with your computer.
- **An agent you connect is another program.** What it reads here goes to the company that runs it.

It opens in its own window if you have Chrome, Edge, Brave, Vivaldi or Chromium, and in your browser if you don’t (`willcall --browser` always uses the browser).

## What it does

- **$10,000 to practice with.** Real games, real prices, the real fee. Nothing you do reaches Polymarket.
- **Buys now, or waits in line.** Buying right away has Polymarket’s fee. Waiting in line at your price has none, but your turn may not come. Practice keeps your place behind everyone who’s really there, and tells you what waiting saved and what it missed.
- **Lets your agents compete.** Up to ten, each with its own $10,000, its own limits and its own line to connect. None can see or touch another’s account or yours. Or let one play with your practice money.
- **Runs a league of AIs.** Claude, GPT, a free model and a coin get the same games every day, pick, and say why. [How to start one](#start-an-ai-league).
- **Shows what really happened.** The money over time, every bet with the reason the agent gave, what fees cost and what waiting saved. It’s yours to take away as a CSV.
- **Lets a maker wait for you.** A maker moves your order while the market moves. One comes with the app, and [yours can be twenty lines of Python](docs/MAKERS.md). A lab plays it through 300 made-up games in seconds and says if it’s better, or just lucky.
- **Says if you bought well.** For each bet, the price when the game started against what you paid. It says something after 20 games, long before winning and losing do.
- **Tells you when.** “Tell me when Hornets cost 38¢ or less.” It looks once a minute while it’s open, and tells you at the top of its pages.
- **Keeps your limits.** The most at risk at once, the most on one order, and when to stop for the day. Agents and makers have to keep them too.

### How practice decides who gets filled, and where it flatters you

It sees the same prices and totals as everyone, not who traded with whom. An order in line starts behind all the shares already waiting at its price or better. It fills when that many have been sold there, when someone sells at its price, or when the price goes through it. When we can’t tell who sold to whom, half counts.

Without a key, Polymarket shows everyone the same copy of who’s waiting, and makes a new one every 30 seconds. So your place in line can be half a minute behind. Before you buy or sell, the app checks a list that’s seconds old, so you can’t get a game’s price that’s already gone. That list only has who wins each game. For totals, spreads and everything that isn’t a game, the price itself can be half a minute old.

Two things look better than they’d be. Real orders move the market and practice ones don’t, so big orders fill too easily. And in practice nobody reacts to you: with real money, others see your order and can step in front of it. One thing looks worse: while Willcall is closed, nobody keeps your place in line. The code is in [`src/practice.rs`](src/practice.rs), next to its tests.

Everyone on your computer shares the few price requests Polymarket allows, and bets go before watching. With orders waiting in more than about 30 markets at once, each line is looked at less than once a minute, and fewer of them fill than would for real.

### How the scoreboard tells skill from luck

Most betting ideas lose money, and a good week proves nothing. So it waits for 50 finished games before it says anything at all.

It takes each account’s finished bets, with the same prices and shares, and lets chance decide every game 4,000 times. If many of those tries do as well, it says it could be luck. Bets on one game count as one, and open bets that are losing count too.

The best of ten agents is easily a lucky one. So the more accounts you compare, the more proof it asks for, and starting an account over or removing it still counts as a try. Even “more than luck, so far” is about made-up money, and can turn.

### Did you buy better than the last price?

The app keeps the last price before each game starts, halfway between buyers and sellers, from prices it already had. If you keep paying less than that, fee included, you’re buying well. To see if it’s luck, a coin decides for every game whether its price moved for you or against you, 4,000 times. It waits for 20 games, and bets on one game count as one.

Bets without that price are left out and counted on the page: bought during the game, sold before it, a start that moved, a game called off, or Willcall wasn’t open. It never fills one in later. Buying under the last price is a good sign, and no promise of profit.

### Your own real bets

The **Notebook** is for bets you made yourself on Polymarket’s site or app. On a market’s page, say how much you bought and at what price. Willcall follows it, settles it when the game ends, and shows what you made after fees, next to your practice. If you sold early or made a mistake, you can write that too, and you can take it all away as a CSV.

It only knows what’s written there. It can’t see your account at Polymarket, and nothing in it buys or sells. If you leave out the losers, what it tells you is wrong. An agent can write one down when you tell it “I bought 100 Hornets at 41¢”. Those are marked, and an agent can’t change or remove anything there. Starting practice over never touches it.

### When real money opens

The code for it is here, tested against a made-up exchange, and switched off in [`src/place.rs`](src/place.rs). It asks you before every order and wants your face, finger or screen lock. It never sends an order twice, even after a crash. It doesn’t send new bets your state doesn’t allow ([`src/states.rs`](src/states.rs)). Agents can only suggest.

## Start an AI league

Every day, all the players get the same games at the same real prices. Each one picks its winners and says why. Everyone starts with $10,000 of made-up money, and you watch the table move.

1. Open Willcall and go to **AI league**.
2. Three players are in already, and they cost nothing: always the favorite, always the home team, and a coin. Press **Start the league**, and they pick right away.
3. To add Claude, GPT, Gemini and others, press **Add an AI**. The easiest way is one key from [OpenRouter](https://openrouter.ai), which has them all and some free ones. Models you run yourself with Ollama or LM Studio are free too.
4. Leave Willcall open. There’s a new sheet every day at noon, New York time. If you open it later, it’s made then, with the games that haven’t started.

**Paid models cost you real money**, usually a few cents a day each. You see how much before you start. Willcall doesn’t send a question that could take the day over your limit, which is $1 until you change it.

The page has a picture to post, and a file with the whole season that anyone can check. [The rules, the costs and the file](docs/LEAGUE.md).

## Connect an agent

Open Willcall, go to **Your agents** and copy the line for yours. It already has the right address of the program on your computer. For Claude Code it looks like this:

    claude mcp add --scope user willcall -- /path/to/willcall mcp

That one bets with your own practice money. To give an agent its own, name it there first, and its line ends with that name:

    claude mcp add willcall-claude -- /path/to/willcall mcp --as claude

Use one line for each agent. An agent that has two can use both accounts.

Start the agent again, keep Willcall open, and ask it: *“What’s in my Willcall account?”*

It works with any agent that speaks [MCP](https://modelcontextprotocol.io) and runs on your computer: Claude Desktop, Codex, Cursor, a small local model in a program like LM Studio, and others. A script works too: [`examples/agent.py`](examples/agent.py) is a whole agent in one short file, and the same page has it ready to copy.

| Tool | What it does |
| --- | --- |
| `find_markets` | Finds games and questions, with their prices |
| `market_details` | One market: prices, fees, who else waits, and its rules |
| `my_account` | Your practice money, bets, orders and limits, and how it’s going |
| `my_results` | How its bets ended, with the reasons it gave, so it can learn from them |
| `practice_bet` | Bets practice money: buy now, wait in line, or let your maker wait. Takes a one-sentence reason |
| `practice_cash_out` | Sells a practice bet |
| `leave_line` | Takes a waiting order out |
| `notebook` | Reads your notebook of real bets, or writes down one you told it about. It isn’t a bet |
| `tell_me_when` | Tells you when a price is there, or reads what you’re waiting for |
| `stop_everything` | Takes every order out and turns betting off |

No tool changes a limit or your maker, or opens another account. An agent with an account of its own doesn’t get the notebook or `tell_me_when`. What an agent reads here goes to the company that runs it. With real money the two practice tools won’t exist: an agent can only write an idea on your page, and you say yes or no.

Something to ask: *“Find tonight’s NBA games. For each one, tell me what buying now costs me over waiting, and wait in line with $50 on the one with the longest odds.”*

## Try a maker

    python3 examples/maker.py                                       # leave it running
    target/release/willcall try-maker http://localhost:9000         # in another terminal

On Windows, write `python` instead of `python3`, and `target\release\willcall`.

The lab says what it saved on every $100 against buying right away, against the maker that comes with Willcall and against staying in one place, how often it filled, and which games went worst. The same seed always gives the same games. Nothing in it is real, and it only talks to your maker. [How to make one](docs/MAKERS.md).

## Change it

[CONTRIBUTING.md](CONTRIBUTING.md) says where things are, and how to run the app on a made-up exchange where prices move all the time. [SECURITY.md](SECURITY.md) says what protects you, and what doesn’t.

## Tests

    cargo test
    cargo build --features rehearsal --target-dir target/rehearsal
    node tests/rehearsal.mjs                          # the whole app against a made-up exchange
    node tests/attack.mjs                             # people and programs with bad intentions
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
