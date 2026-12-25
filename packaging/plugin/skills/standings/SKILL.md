---
name: standings
description: How someone’s agents are doing against each other and against them, and whether it’s skill or luck. Use when they ask who’s winning, how their agents are doing, or for the scoreboard.
allowed-tools: mcp__plugin_willcall_willcall__scoreboard mcp__willcall__scoreboard
---

1. Call `scoreboard`.
2. Show a small table: name, money now, finished bets, and “skill or luck” in the words the tool uses. Keep its order. Call the customer “You”.
3. Two sentences under it: who’s ahead, and if that means anything yet. Under 50 finished games it doesn’t. The best of many is easily a lucky one.
4. If two are close, or someone fell far from their high point, say it in one more line.

Only the customer on the board? Say that agents can have $10,000 of their own to compete with, and offer to open the page where they add one, with `open_willcall`. If they say yes, tell them to go to Your agents and give it a name.

Don’t bet anything from here, and don’t tell anyone to bet more to catch up.

If there are no Willcall tools, it isn’t installed. The one line that installs it is at https://github.com/af0nx/willcall-app.
