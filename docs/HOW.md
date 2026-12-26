# How Willcall works

What’s behind the numbers, and where they’re kinder to you than real life would be. For what it does on your computer, see [SECURITY.md](../SECURITY.md).

## How practice decides who gets filled, and where it flatters you

It sees the same prices and totals as everyone, not who traded with whom. An order in line starts behind all the shares already waiting at its price or better. It fills when that many have been sold there, when someone sells at its price, or when the price goes through it. When we can’t tell who sold to whom, half counts.

Without a key, Polymarket shows everyone the same copy of who’s waiting, and makes a new one every 30 seconds. So your place in line can be half a minute behind. Before you buy or sell, the app checks a list that’s seconds old, so you can’t get a game’s price that’s already gone. That list only has who wins each game. For totals, spreads and everything that isn’t a game, the price itself can be half a minute old.

Two things look better than they’d be. Real orders move the market and practice ones don’t, so big orders fill too easily. And in practice nobody reacts to you: with real money, others see your order and can step in front of it. One thing looks worse: while Willcall is closed, nobody keeps your place in line. The code is in [`src/practice.rs`](../src/practice.rs), next to its tests.

Everyone on your computer shares the few price requests Polymarket allows, and bets go before watching. With orders waiting in more than about 30 markets at once, each line is looked at less than once a minute, and fewer of them fill than would for real.

## How the scoreboard tells skill from luck

Most betting ideas lose money, and a good week proves nothing. So it waits for 50 finished games before it says anything at all.

It takes each account’s finished bets, with the same prices and shares, and lets chance decide every game 4,000 times. If many of those tries do as well, it says it could be luck. Bets on one game count as one, and open bets that are losing count too.

The best of ten agents is easily a lucky one. So the more accounts you compare, the more proof it asks for, and starting an account over or removing it still counts as a try. Even “more than luck, so far” is about made-up money, and can turn.

## Did you buy better than the last price?

The app keeps the last price before each game starts, halfway between buyers and sellers, from prices it already had. If you keep paying less than that, fee included, you’re buying well. To see if it’s luck, a coin decides for every game whether its price moved for you or against you, 4,000 times. It waits for 20 games, and bets on one game count as one.

Bets without that price are left out and counted on the page: bought during the game, sold before it, a start that moved, a game called off, or Willcall wasn’t open. It never fills one in later. Buying under the last price is a good sign, and no promise of profit.

## Your own real bets

The **Notebook** is for bets you made yourself on Polymarket’s site or app. On a market’s page, say how much you bought and at what price. Willcall follows it, settles it when the game ends, and shows what you made after fees, next to your practice. If you sold early or made a mistake, you can write that too, and you can take it all away as a CSV.

It only knows what’s written there. It can’t see your account at Polymarket, and nothing in it buys or sells. If you leave out the losers, what it tells you is wrong. An agent can write one down when you tell it “I bought 100 Hornets at 41¢”. Those are marked, and an agent can’t change or remove anything there. Starting practice over never touches it.

### Were you good, or lucky?

Bring everything you ever bet, and it tells you. Paste it on the Notebook page or drop a file there:

- rows copied from a spreadsheet, with or without the names of the columns
- a CSV from any exchange, sportsbook or tracker
- lines you type, like `12/3 Lakers -150 $50 W` or `Hornets 41c 100 shares lost`

Bets in units work too: it asks once how many dollars a unit is.

Prices can be 41¢, 0.41, −150, +120 or 1.91. You see every row the way Willcall read it, with what it couldn’t read and why. You fix a row or leave it out, and only then is anything written down. It never guesses money: when a row doesn’t add up, it says so and asks. The same bet brought twice counts once. The list is read on your computer and goes nowhere.

Some places write one row when you buy and another when money comes back. Willcall puts them together as one bet. If nothing ever came back, the bet stays open until you say it lost.

Polymarket US has no file with your bets. If all you have is screenshots, show them to your own AI agent and ask it to put them in your notebook. The rows wait on the page until you say yes. What you show an agent goes to the company that runs it.

Then it answers, the same way [the scoreboard does](#how-the-scoreboard-tells-skill-from-luck). The price you paid, fee included, is the chance your bet had. It plays your bets 4,000 times with those chances and counts how often chance does as well as you. Before 50 finished games it only says how many are missing. After that it also looks at favorites and underdogs, at each sport, and at bets made before and during the game, each one only when it has 50 games of its own.

What to know about it:

- **Bets on one game count as one.** Most lists don’t say which game a bet was on, so it’s found by the team and the day. When it can’t tell two games apart, it counts them as one, which makes the answer more careful. Bets without a day, or that don’t say who played, are counted together, and the page says how many there are.
- **Football is counted by week,** because people bet on Sunday’s game all week long.
- **It only knows what you brought.** Leave out the losers, and it’s wrong.
- **It says what happened.** It never says what to bet, or that anything will work.
- **The picture has no dollars on it** unless you turn them on. It’s drawn on your computer.
- **We’ve only tried it with made-up lists.** The columns of real files were put together from what tools and people show in public. If yours isn’t read right, you can say what each column is, and [tell us](https://github.com/af0nx/willcall-app/issues/new/choose) its first line, without your bets.

## When real money opens

The code for it is here, tested against a made-up exchange, and switched off in [`src/place.rs`](../src/place.rs). It asks you before every order and wants your face, finger or screen lock. It never sends an order twice, even after a crash. It doesn’t send new bets your state doesn’t allow ([`src/states.rs`](../src/states.rs)). Agents can only suggest: the tools that bet practice money don’t exist there, and you say yes or no to every idea on your page.
