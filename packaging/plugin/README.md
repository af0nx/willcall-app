# Willcall for your agent

Real prices on tonight’s games from Polymarket US, and $10,000 of made-up money for your agent to bet with. There’s no account to make and no real money in it.

## Claude Code

    claude plugin install willcall --marketplace af0nx/willcall-app

That’s all of it: the program comes with the plugin, on Mac, Windows and Linux.

## Codex

First [install Willcall](https://github.com/af0nx/willcall-app#get-it), and then:

    codex plugin marketplace add af0nx/willcall-app
    codex plugin add willcall@willcall

## Four things to type

- `/willcall:tonight` tells you what’s on, what it costs, and one honest opinion.
- `/willcall:picks` has your agent play today’s round of your AI league, against other AIs and a coin.
- `/willcall:roast` roasts your bets with the real numbers.
- `/willcall:standings` says who’s ahead, you or your agents, and if it’s only luck.

In Codex they’re in the list you get when you type `$`. Or just ask.

## What it does on your computer

The first question opens Willcall, without a window. It asks Polymarket US for public prices, and talks to nobody else unless you set that up. It stays open after your agent closes, so waiting orders are still watched. Say “open Willcall” to see its page. **Quit Willcall** at the bottom of it closes it.

What your agent reads here goes to the company that runs your agent.

[The code](https://github.com/af0nx/willcall-app) · [What protects you, and what doesn’t](https://github.com/af0nx/willcall-app/blob/main/SECURITY.md) · [License](LICENSE.md)
