# Security

## Found a problem?

Use **Report a vulnerability** on this repository’s Security tab. Please don’t open a public issue, and never send anyone your key.

## In this version

There’s only practice money. The app can’t take a key, and it has no way to send an order: `tests/closed.mjs` opens the normal app, bets with it, and checks that the only thing it ever talked to is Polymarket’s public prices. The rest of this page is about real money, which is switched off.

If you add your own maker, Willcall tells it which market you want, how many shares and up to what price. It never gets your balance or a key. It can only name a price, and the app never goes over your most.

## Where your key is

In your computer’s password store: Keychain on a Mac, Credential Manager on Windows, your desktop’s keyring on Linux. It’s in none of our files, on no page, in no log, and in no answer to an agent. It leaves the store only to sign requests to `api.polymarket.us`. The key itself is never sent.

Polymarket’s documentation lists nothing a key could withdraw money with. It can trade, and bad trades lose money.

## What protects your account

| Who | What stops them |
| --- | --- |
| A website you visit | It can’t reach the app: the app checks which address and which page every request comes from |
| Another person’s browser on your network | The app only listens on your own computer |
| An agent that goes wrong or is tricked by something it read | It can only write ideas, take orders out and stop everything. Every order needs your passkey. The tools that bet practice money don’t exist here |
| A maker that goes wrong | Makers only work with practice money |
| Someone at your unlocked computer | Your passkey, for every order, for connecting, and for raising a limit |
| A lost answer or a crash | The order is written down before it’s sent, and looked for before anything else happens |

## What doesn’t

**A bad program running as you.** It can do what you can do. Depending on your system it may be able to read your password store, and then it has your key and doesn’t need this app. On Windows and on most Linux desktops, programs that run as you usually can. This includes agents you let run commands on your computer: the agent’s tools here can’t bet, but a program it starts could go around them. Only run what you trust, and keep in the account only what you can lose.

**The state you’re in.** We ask you. We don’t check.

**A closed app.** Orders in line stay at Polymarket when Willcall is closed, and the limit for the day isn’t watched. Press **Stop everything** first.

If you think someone has your key, revoke it at [polymarket.us/developer](https://polymarket.us/developer). It stops working everywhere.

## Has anyone checked this?

Not yet. Nobody outside the people who wrote it has reviewed this code, and it has never placed a real order. That’s why real money is closed.
