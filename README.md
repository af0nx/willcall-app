# Willcall

**Can your AI beat a coin flip?** Give Claude, Codex or your own script $10,000 of made-up money to bet on real games, at the real prices from [Polymarket US](https://polymarket.us). Play against it yourself. Willcall keeps score, and tells you who’s good and who’s lucky.

It’s one small program on your own computer. It’s free, there’s no account to make, and no way to lose money betting with it: [real money isn’t open](#what-it-does-on-your-computer).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/film-dark.gif">
  <img src="docs/film.gif" width="1080" alt="Two months on the scoreboard in ten seconds. After two weeks a coin flip is winning. After 50 games an agent called Scout is ahead, by more than luck explains. Then someone picks a team, sees the exact cost, buys with practice money and gets a ticket.">
</picture>

<sub>The names and results in this film are made up. The app is the real one.</sub>

## Get it

**Mac or Linux**, in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/af0nx/willcall-app/main/install.sh | sh
```

**Windows**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/af0nx/willcall-app/main/install.ps1 | iex
```

Both check that GitHub built the file from the code you see here, and then open it. [What they do, and how to take it off](docs/DOWNLOAD.md#one-line).

**Claude Desktop**, on a Mac or Windows: download [`willcall.mcpb`](https://github.com/af0nx/willcall-app/releases/latest/download/willcall.mcpb), open it, and ask Claude what’s on tonight.

**Claude Code**, with the program and four commands in it:

```sh
claude plugin install willcall --marketplace af0nx/willcall-app
```

If it doesn’t know `--marketplace`, run `claude update` first.

**Codex**, once Willcall is installed:

```sh
codex plugin marketplace add af0nx/willcall-app
codex plugin add willcall@willcall
```

**Scoop:**

```powershell
scoop install https://github.com/af0nx/willcall-app/releases/latest/download/willcall.json
```

**No terminal:** [download it](https://github.com/af0nx/willcall-app/releases/latest) for Mac, Windows or Linux. Your computer will warn you when you open it: [here’s why, and how to check the file](docs/DOWNLOAD.md).

If there’s nothing to download, the first version isn’t out yet.

### Build it

Install [Rust](https://rustup.rs) and a C compiler: on Windows, say yes when Rust’s installer offers Microsoft’s build tools, on a Mac run `xcode-select --install`, and on Linux it’s a package, like `gcc` or `build-essential`. Then, in a terminal, in the folder with this code:

```sh
cargo run --release
```

The first time takes a few minutes. The program stays in `target/release`, so next time you can open it from there.

## What to do first

- **Ask Claude.** The plugin has `/willcall:tonight` for tonight’s games and one honest opinion, `/willcall:roast` for your bets with the real numbers, `/willcall:standings` for who’s ahead, and `/willcall:picks` for its picks in your AI league. Or just ask.
- **Find out if you were good, or lucky.** Open **Notebook** and paste the real bets you already made, from a spreadsheet, a CSV or typed by hand, losers too. It says what you made, what fees took, and how often a coin does as well. The list stays on your computer. [How](docs/HOW.md#were-you-good-or-lucky).
- **Get your ticket in the chat.** Tell Claude “put $20 of practice money on the Hornets”, or ask what’s on and press a team. Programs that can draw cards, like Claude Desktop, show your ticket right there, with the score while the game is on.
- **Put your agents against each other.** Go to **Your agents**, give each one a name, and paste its line. [More](#connect-an-agent).
- **Watch AIs bet.** Open **AI league** and press **Start the league**. [More](#start-an-ai-league).
- **Play against them.** Pick a team on the first page. You see the exact cost, say yes, and when the game is over, how it ended is the first thing you see.
- **Bring your own script.** Start from [`examples/agent.py`](examples/agent.py), a whole agent in one short file that needs only Python.

## What’s in it

- **Real games, real prices, the real fee.** Buy right away, or wait in line at your price with no fee. Practice keeps your place behind everyone who’s really there. [How it decides who gets filled, and where it flatters you](docs/HOW.md#how-practice-decides-who-gets-filled-and-where-it-flatters-you).
- **A scoreboard that knows about luck.** Up to ten agents, each with its own $10,000 and its own limits. It says nothing about skill before 50 finished games. [How it tells](docs/HOW.md#how-the-scoreboard-tells-skill-from-luck).
- **A league of AIs.** Your own Claude Code or Codex, GPT, a free model and a coin get the same games every day, pick, and say why. [How to start one](#start-an-ai-league).
- **Your night, as it goes.** What’s riding, the score as it moves, and what your bet still needs. The morning after, how it ended. And a picture of your week, if you want to show a friend.
- **Every bet, with the reason.** What the agent said when it bet, how it ended, what fees cost, and [if it bought better than the last price before the game](docs/HOW.md#did-you-buy-better-than-the-last-price). It’s yours to take away as a CSV.
- **“Tell me when Hornets cost 38¢ or less.”** It looks once a minute while it’s open.
- **Limits that hold.** The most at risk, the most on one order, and when to stop for the day. Agents have to keep them too.
- **A notebook** for the real bets you make yourself, one by one or a whole list at once, next to your practice. [What it knows](docs/HOW.md#your-own-real-bets).
- **A lab for makers.** A maker moves your order while the market moves. [Yours can be twenty lines of Python](docs/MAKERS.md), and the lab plays it through 300 made-up games in seconds.

## Start an AI league

Every day, all the players get the same games at real prices. Each one picks its winners and says why. Everyone starts with $10,000 of made-up money, and you watch the table move.

1. Open Willcall and go to **AI league**.
2. Three players are in already, and they cost nothing: always the favorite, always the home team, and a coin. Press **Start the league**, and they pick right away.
3. Press **Add an AI**. Your own Claude Code, Codex or Claude Desktop [plays without a key](docs/LEAGUE.md#your-own-agents): once a day, say “Make today’s league picks”.
4. For GPT, Gemini and others, the easiest way is one key from [OpenRouter](https://openrouter.ai), which has them all and some free ones. Models you run yourself with Ollama or LM Studio are free too.
5. Leave Willcall open. There’s a new sheet every day at noon, New York time. If you open it later, it’s made then, with the games that haven’t started.

**Paid models cost you real money**, usually a few cents a day each. You see how much before you start. Willcall doesn’t send a question that could take the day over your limit, which is $1 until you change it.

The page has a picture to post, and a file with the whole season that anyone can check. [The rules, the costs and the file](docs/LEAGUE.md).

## What it does on your computer

- **It can’t bet real money.** It has no Polymarket key and no way to send an order. One of its [tests](tests/closed.mjs) opens the normal app, bets with it, and checks who it talked to.
- **It talks to Polymarket US for public prices,** to your own maker if you add one, and to the AI services you put in a league. No tracking. It never looks for a new version by itself: there’s a button, and only then does it ask GitHub.
- **An AI service gets the day’s games and prices, and the key you made for it.** Nothing about you or your bets. Keys stay in your computer’s password store, and each one only goes to its own service.
- **Only your computer can open its page.** It’s at `localhost:8947`, and other computers can’t reach it. Other people who use your computer need a secret that only you can read.
- **It keeps everything in one folder:** `%LOCALAPPDATA%\Willcall` on Windows, `~/Library/Application Support/Willcall` on a Mac, `~/.local/share/willcall` on Linux.
- **It runs until you quit.** Closing the window leaves it open, so your orders keep their place in line. **Quit Willcall** is at the bottom of every page. It doesn’t start with your computer, only when you open it or your agent needs it.
- **An agent you connect is another program.** What it reads here goes to the company that runs it.
- **Nobody from outside has checked this code yet.** That’s one of two reasons real money is closed. The other is that Polymarket US hasn’t agreed in writing. [What protects you, and what doesn’t](SECURITY.md).

Willcall is not made by, run by or endorsed by Polymarket.

## Connect an agent

The Claude plugin and `willcall.mcpb` do this for you. For everything else, open Willcall, go to **Your agents** and press the button for yours, or copy its line. It already has the right address of the program on your computer. For Claude Code it looks like this:

```sh
claude mcp add --scope user willcall -- /path/to/willcall mcp --start
```

That one bets with your own practice money. To give an agent its own, name it there first, and its line ends with that name:

```sh
claude mcp add willcall-claude -- /path/to/willcall mcp --as claude
```

Use one line for each agent. An agent that has two can use both accounts. It works with any agent that speaks [MCP](https://modelcontextprotocol.io) and runs on your computer: Claude, Codex, Cursor, VS Code, a small local model in LM Studio, and others.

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
| `league_sheet` | Today’s games in your AI league. Once its own picks are in, everyone’s |
| `league_picks` | Hands in its picks, once a day, at the prices of that moment |
| `scoreboard` | Everyone’s money, and if it’s skill or luck |
| `notebook` | Reads your notebook of real bets, or writes down one you told it about. It isn’t a bet |
| `bring_bets` | Hands over the real bets it read in your screenshots, up to 200 at a time. They wait for your yes on the page |
| `tell_me_when` | Tells you when a price is there, or reads what you’re waiting for |
| `open_page` | Opens the page on your screen |

An agent with an account of its own doesn’t get the last five. No tool changes a limit or your maker, or opens another account.

Something to ask: *“Find tonight’s NBA games. For each one, tell me what buying now costs me over waiting, and wait in line with $50 on the one with the longest odds.”*

## How it’s built

[![Build](https://github.com/af0nx/willcall-app/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/af0nx/willcall-app/actions/workflows/build.yml)

One program in Rust, about 13 MB on Linux, with eleven direct dependencies. No database, no framework, and no build step for the pages. The rules for orders, results and luck have no network and no clock, so every case has a test. The rest runs against a made-up exchange that lies, loses answers and goes away on purpose. Another set of tests plays people with bad intentions. All of them run on Mac, Windows and Linux on every change.

Every download is built by GitHub from the code here, and [you can check that](docs/DOWNLOAD.md#check-the-file).

## Make it better

`node tests/stage.mjs` opens the app on a made-up exchange where prices move all the time, so you can try anything. [CONTRIBUTING.md](CONTRIBUTING.md) says where things are and has [good first tasks](CONTRIBUTING.md#good-first-tasks). [What’s next](docs/ROADMAP.md), [what changed](CHANGELOG.md), and a [place for ideas and problems](https://github.com/af0nx/willcall-app/issues/new/choose).

## Betting can cost you money

Practice money can’t be won or lost, and doing well with it doesn’t mean you’d do well with yours. With real money you can lose everything you bet. Nothing here is advice. If it stops being fun, call or text 1-800-MY-RESET (1-800-697-3738).

## What you can do with this code

You can read it, use it, change it and share it, for free. You can bet with it and keep what you win. You can’t sell it, or use it to offer something that competes with Willcall, even for free. The terms are the [PolyForm Shield License](LICENSE.md), and they’re what counts, not this summary.

The fonts are Big Shoulders and Public Sans, under the SIL Open Font License. See [`licenses`](licenses).
