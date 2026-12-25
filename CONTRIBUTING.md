# Working on Willcall

You need [Rust](https://rustup.rs) and [Node](https://nodejs.org) 22 or newer. There’s nothing else to install, and no account to make.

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
| `src/alerts.rs` | “Tell me when”: watches the lists of prices |
| `src/makers.rs` | Who moves an order in line. See [docs/MAKERS.md](docs/MAKERS.md) |
| `src/lab.rs` | `willcall try-maker`: made-up games to try a maker on, played by the same rules as practice |
| `src/market.rs` | Live prices |
| `src/agents.rs` | The tools agents get, over MCP |
| `src/pages.rs`, `src/ui/` | The pages. No framework and no build step |
| `src/tonight.rs` | The first page: what’s riding, the score, what it takes, and the next games. It never waits for the exchange |
| `src/morning.rs` | Coming back: how the night ended, in three lines, with one thing worth knowing. It never says to bet more, and a test reads it for that |
| `src/faces.rs` | Faces for teams, agents and you, drawn by us. Nobody’s logo |
| `src/week.rs`, `src/ui/picture.js` | A picture of your week or your agents, drawn in your browser |
| `src/how.rs` | “How it works” |
| `src/welcome.rs` | What’s wrong with this computer or the connection, in words |
| `tests/nights.mjs` | The nights of someone who practices. `rehearsal.mjs` runs them, and `browser.mjs` runs the part that needs eyes |
| `src/states.rs` | Where new bets aren’t allowed |
| `tests/pretend_exchange.mjs` | A made-up Polymarket US that checks what it’s sent and misbehaves when told to |

## Before you send a change

    cargo test
    cargo build --features rehearsal --target-dir target/rehearsal && node tests/rehearsal.mjs && node tests/attack.mjs

`node tests/rehearsal.mjs practice,makers` runs only those stories.

- If you change `src/lab.rs` or `src/practice.rs`, run `node examples/table.mjs --check` too: the table in `examples/README.md` may be out of date.
- A bug comes with a test that fails without the fix.
- Anything that can send, cancel or price an order needs a story in `tests/rehearsal.mjs`.
- These don’t change without a long talk first: agents can’t bet real money, an agent never gets to another account, every real order needs a passkey, an order is written down before it’s sent, and nothing is sent twice.
- Words on the pages are short and plain. If you wouldn’t say it to a friend, write it again.
- Think twice before adding a dependency. People trust this with a key.

## Whose code it is

Your change stays yours. By sending it, you say you wrote it, or may share it, and you let Willcall use it, change it and give it out under any terms, including in things we sell. Everyone else gets it under [the same license](LICENSE.md) as the rest.

## Good things to work on

- Makers. Better ones, and new ideas for [`examples`](examples). `willcall try-maker` says how yours does, and [docs/MAKERS.md](docs/MAKERS.md#share-yours) how to send it.
- Polymarket’s live stream. It needs a key, so today’s public prices are copies up to 30 seconds old. Real money shouldn’t open without it.
- Sending notifications when an order fills.
- Trying it on a Mac and on Windows. It’s been used on Linux so far.
- `src/states.rs`, when a rule changes. Link to where it says so.

A security problem goes to the address in [SECURITY.md](SECURITY.md), not to a public issue.
