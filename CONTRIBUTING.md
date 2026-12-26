# Working on Willcall

You need [Rust with a C compiler](README.md#build-it) and [Node](https://nodejs.org) 22 or newer. There’s nothing else to install, and no account to make.

    cargo run                        # the app, with practice money and live prices
    node tests/stage.mjs             # the app on a made-up exchange, where prices move all the time
    node tests/stage.mjs --real      # the same, with a made-up real account and its key

`stage` never leaves your computer. It’s the place to try anything that touches real orders.

## Where things are

| File | What it does |
| --- | --- |
| `src/orders.rs` | The rules: limits, what to do next, what an answer means. No network and no clock, so every case has a test |
| `src/office.rs` | Carries it out. The only file that sends orders |
| `src/house.rs` | Real account or practice account, decided when the app opens |
| `src/polymarket.rs` | Polymarket US with a key |
| `src/practice.rs` | The practice account |
| `src/door.rs` | How your own programs find the running copy, and know it’s really Willcall |
| `src/players.rs` | Agents with a practice account of their own. Each one is an office with its own folder and secret |
| `src/results.rs` | What became of every bet, and how much of it luck explains. No network and no clock |
| `src/scores.rs` | The scoreboard, the results pages and the CSV |
| `src/start.rs` | The price when a game started, and if someone keeps buying better than that. No network and no clock |
| `src/notebook.rs` | Real bets people made themselves and wrote down. It can’t send anything |
| `src/bring.rs` | Reads a list of bets: a spreadsheet, a CSV or typed lines. It never guesses money. No network and no clock |
| `src/same.rs` | Which bets are on the same game, when all there is is a name and a day. No network and no clock |
| `src/honest.rs` | Good, or lucky? What the notebook’s bets say, and what’s missing before they say anything. No network and no clock |
| `src/brought.rs`, `src/ui/bring.js`, `src/ui/verdict.js` | The pages for that: the rows that wait for a yes, the answer, and its picture |
| `src/alerts.rs` | “Tell me when”: watches the lists of prices |
| `src/league.rs` | The rules of the AI league, its seals and its file. No network and no clock. See [docs/LEAGUE.md](docs/LEAGUE.md) |
| `src/brains.rs` | The AI services a league can ask, and what a question can cost |
| `src/season.rs` | Runs the league: when, who is asked, and what’s on disk before that |
| `src/hand.rs` | People’s own agents in the league: the sheet they get, handing in, and what they hear only after that |
| `src/table.rs`, `src/ui/league.js` | The league’s pages, and the picture people post |
| `src/makers.rs` | Who moves an order in line. See [docs/MAKERS.md](docs/MAKERS.md) |
| `src/lab.rs` | `willcall try-maker`: made-up games to try a maker on, played by the same rules as practice |
| `src/market.rs` | Live prices |
| `src/agents.rs` | The tools agents get, over MCP |
| `src/own.rs` | What only your own agent gets, and two of those tools: the scoreboard, and opening the page |
| `src/cards.rs`, `src/ui/card.*` | A bet as a ticket in the conversation, for programs that draw cards. It has no way to bet, and it fetches nothing |
| `src/wake.rs` | Opens Willcall when an agent asks something and it’s closed |
| `src/newer.rs` | “Look for a new version”, only when someone presses it |
| `src/pages.rs`, `src/ui/` | The pages. No framework and no build step |
| `src/tonight.rs` | The first page: what’s riding, the score, what it takes, and the next games. It never waits for the exchange |
| `src/morning.rs` | Coming back: how the night ended, in three lines, with one thing worth knowing. It never says to bet more, and a test reads it for that |
| `src/faces.rs` | Faces for teams, agents and you, drawn by us. Nobody’s logo |
| `src/week.rs`, `src/ui/picture.js` | A picture of your week or your agents, drawn in your browser |
| `src/how.rs` | “How it works” |
| `src/welcome.rs` | What’s wrong with this computer or the connection, in words |
| `tests/nights.mjs` | The nights of someone who practices. `rehearsal.mjs` runs them, and `browser.mjs` runs the part that needs eyes |
| `src/states.rs` | Where new bets aren’t allowed |
| `tests/league.mjs`, `tests/hands.mjs` | Days of an AI league in seconds, and people’s own agents in it. `rehearsal.mjs` runs both |
| `tests/pretend_exchange.mjs` | A made-up Polymarket US that checks what it’s sent and misbehaves when told to |
| `tests/pretend_minds.mjs` | Made-up AI services that do the same: late, confused, greedy, or eager to cheat |
| `tests/cards.mjs`, `tests/chat.mjs` | The ticket in a conversation, and a pretend chat to press it in |
| `install.sh`, `install.ps1` | The one line that installs it |
| `packaging/` | The file for Claude Desktop, the plugin, Homebrew, Scoop, winget and the AUR. [How each is made](packaging/README.md) |

## Before you send a change

    cargo test
    cargo build --features rehearsal --target-dir target/rehearsal
    node tests/rehearsal.mjs                          # the whole app against a made-up exchange
    node tests/attack.mjs                             # people and programs with bad intentions

These run by themselves on Mac, Windows and Linux when you send it, with a few more:

    CHROME=/path/to/chrome node tests/browser.mjs     # the pages, in a real browser with a made-up passkey
    CHROME=/path/to/chrome node tests/bets.mjs        # someone’s real bets: paste a list, fix a row, say yes, read the answer
    cargo build && node tests/lab.mjs                 # the lab, with makers that are broken on purpose
    node tests/closed.mjs                             # the normal app: no key, no order, and it only talks to the public prices
    node tests/packages.mjs target/debug/willcall     # everything in packaging says the same as the program
    node tests/install.mjs target/debug/willcall      # the one line that installs it, with a made-up GitHub

A build with `rehearsal` can only talk to your own computer. A normal build has Polymarket’s address inside, and no setting changes it.

`node tests/rehearsal.mjs practice,makers` runs only those stories.

- If you change `src/lab.rs` or `src/practice.rs`, run `node examples/table.mjs --check` too: the table in `examples/README.md` may be out of date.
- A bug comes with a test that fails without the fix.
- Anything that can send, cancel or price an order needs a story in `tests/rehearsal.mjs`.
- These don’t change without a long talk first: agents can’t bet real money, an agent never gets to another account, every real order needs a passkey, an order is written down before it’s sent, and nothing is sent twice.
- Words on the pages are short and plain. If you wouldn’t say it to a friend, write it again.
- Think twice before adding a dependency. People trust this with a key.

## Whose code it is

Your change stays yours. By sending it, you say you wrote it, or may share it, and you let Willcall use it, change it and give it out under any terms, including in things we sell. Everyone else gets it under [the same license](LICENSE.md) as the rest.

## Good first tasks

Small ones, and none needs you to know the rest of the code. Say in [an issue](https://github.com/af0nx/willcall-app/issues/new/choose) that you’re on it, so two people don’t do the same.

1. **Try it on a Mac or on Windows, and tell us what you saw.** It’s been used on Linux so far. Where did you stop, and what did you expect? No code needed.
2. **A maker for [`examples`](examples).** Twenty lines of Python can do. `willcall try-maker` says how yours does, and [docs/MAKERS.md](docs/MAKERS.md#share-yours) how to send it.
3. **A download for Linux on ARM,** for a Raspberry Pi or a small server. GitHub has machines for it: one more line in `package`, in [`build.yml`](.github/workflows/build.yml), and one in `install.sh`.
4. **`willcall` in more places.** The files for [Homebrew, Scoop, winget and the AUR](packaging/README.md) are here. Try one on your system and fix what’s wrong with it.
5. **A rule that changed.** [`src/states.rs`](src/states.rs) says where new bets aren’t allowed. Link to where it says so.
6. **An example agent for a local model,** next to [`agent.py`](examples/agent.py): the same tools, with the model asked in between.

Bigger ones, worth a talk first, are in [what’s next](docs/ROADMAP.md).

A security problem goes to the address in [SECURITY.md](SECURITY.md), not to a public issue.
