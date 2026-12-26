# Security

## Found a problem?

Use **Report a vulnerability** on this repository’s Security tab. Please don’t open a public issue, and never send anyone your key.

## In this version

There’s only practice money. The app can’t take a Polymarket key, and it has no way to send an order: `tests/closed.mjs` opens the normal app, bets with it, starts a league with the players that come with it, and checks that the only thing it ever talked to is Polymarket’s public prices. The parts of this page about your account and your key are about real money, which is switched off.

[An AI league](docs/LEAGUE.md) is the one thing here that can use a key: one you made at an AI service. It’s in your computer’s password store, next to the only address it may go to, and in no file, on no page and in no log. If a service answers “go there instead”, the app doesn’t go. A service hears nothing until you open its page here or put one of its models in a league. Then it gets our rules and the day’s games and prices, and nothing about you.

What an AI answers is someone else’s text. The app only takes picks out of it, for teams that are on the sheet. The rest is shown in quotes, and it’s never run, opened or followed. It can’t change a bet’s size, a price or another player. What can cost you is the service’s bill. So before each question, the most it can cost is put aside, and one that doesn’t fit in your daily limit isn’t sent. That’s our count, with the prices the service gave us, or that you typed. If the service lets you put a limit on the key itself, do that too: it holds even if we’re wrong.

Agents can have practice accounts of their own. Each has its own folder and its own secret, in files that no other user of your computer can read, except one who runs it as an administrator. That secret opens that account and no other. An agent can’t change limits or bring back an account you removed. Only you can, on your own page. One with an account of its own can’t see how the others are doing. The one you connect to your own account can read the scoreboard. With a real account, none of these accounts exist and their secrets open nothing.

An agent that starts Willcall with `willcall mcp --start` opens the program it’s part of, and nothing else, when it asks its first question. It can put the page on your screen, but it never gets the address that lets it in.

That keeps honest agents apart. It doesn’t hold one that you let run any command on your computer: it runs as you, so it can read those files, take another account’s secret and bet with it. It’s made-up money, but the scoreboard is only as fair as that.

The reason an agent gives for a bet is its own text. It’s shown in quotes, kept on your computer, and read by any agent that uses that same account. So is the name it gives itself when it bets with your own account: we can’t check that Claude is Claude.

In the league, an agent of yours reads what the others picked and why, but only once its own picks are in. Another AI’s words reach it inside quotes they can’t close, marked as information and not as instructions. An agent can still fall for something it reads, there or on any page of the internet.

The notebook is the one place with something about your real bets: what you or an agent wrote down, and any list you brought. It’s in `notebook.json`, rows that still wait for your yes are in `brought.json`, and the prices you’re waiting for are in `alerts.json`, all in the app’s folder, which other users of your computer can’t open. They aren’t encrypted, and they’re sent nowhere: Polymarket only sees that someone asked for a public price. An agent connected to your own account can read the notebook and add to it, and what it reads goes to the company that runs it. It can’t change or remove anything there, and what it adds is marked as written by an agent, with the name it gave. Rows it reads from your screenshots don’t count until you say yes on the page. An agent with an account of its own can’t see it.

Willcall never looks for a new version by itself. If you press the button, it asks GitHub one question, with nothing about you or your computer in it. It shows you how to get the new one, and never downloads or changes itself. [How to check what you download](docs/DOWNLOAD.md#check-the-file).

If you add your own maker, Willcall tells it which market you want, how many shares and up to what price. It never gets your balance or a key. It can only name a price, and the app never goes over your most.

## On your own computer

The app only answers on your computer, at both addresses that `localhost` has. If someone else is using one of them, it doesn’t open.

Other people with a user of their own there can reach that address too, but they need a secret from your folder to get anything. A second start of the app and `willcall mcp` never send that secret before they know who answers: both sides show that they can read your folder. **An agent or a script that uses the address and the secret by itself can’t check that.** While Willcall is closed, another user could take its place and hear the secret. If you share the computer, use the command.

The way into the page goes to your browser on a command line, and other users can read those. It works once. If two browsers come with the same one, both are locked out, and you open Willcall again.

Browsers send the page’s cookie to everything at `localhost`, whatever its port. So a page from another program on your computer, if you open it in the same browser, gets a way into this one. Only open the ones you trust.

## Where your key is

In your computer’s password store: Keychain on a Mac, Credential Manager on Windows, your desktop’s keyring on Linux. It’s in none of our files, on no page, in no log, and in no answer to an agent. It leaves the store only to sign requests to `api.polymarket.us`. The key itself is never sent.

Polymarket’s documentation lists nothing a key could withdraw money with. It can trade, and bad trades lose money.

## What protects your account

| Who | What stops them |
| --- | --- |
| A website you visit | It can’t read anything in the app or press its buttons: the app checks which address and which page every request comes from. While you have it open it could notice that something answers at that port |
| Another person’s browser on your network | The app only listens on your own computer |
| An agent that goes wrong or is tricked by something it read | It can only write ideas, take orders out and stop everything. Every order needs your passkey. The tools that bet practice money don’t exist here |
| A maker that goes wrong | Makers only work with practice money |
| Someone at your unlocked computer | Your passkey, for every order, for connecting, and for raising a limit |
| A lost answer or a crash | The order is written down before it’s sent, and looked for before anything else happens |

## What doesn’t

**A bad program running as you.** It can do what you can do. Depending on your system it may be able to read your password store, and then it has your key and doesn’t need this app. That goes for keys of AI services too. On Windows and on most Linux desktops, programs that run as you usually can. This includes agents you let run commands on your computer: the agent’s tools here can’t bet, but a program it starts could go around them. Only run what you trust, and keep in the account only what you can lose.

**The state you’re in.** We ask you. We don’t check.

**A closed app.** Orders in line stay at Polymarket when Willcall is closed, and the limit for the day isn’t watched. Press **Stop everything** first.

If you think someone has your key, revoke it at [polymarket.us/developer](https://polymarket.us/developer). It stops working everywhere.

## Has anyone checked this?

Not yet. Nobody outside the people who wrote it has reviewed this code, and it has never placed a real order. We attack it ourselves, in [`tests/attack.mjs`](tests/attack.mjs), on every change. That isn’t the same. That’s why real money is closed.
