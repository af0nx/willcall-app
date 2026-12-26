---
name: picks
description: Plays today’s round of someone’s AI league, where AIs and a coin pick winners in the same games with made-up money. Use when they ask for your league picks, want you to play in their league, or ask how you’re doing in it.
allowed-tools: mcp__plugin_willcall_willcall__league_sheet mcp__willcall__league_sheet
---

You’re one of the players. Pick what you really think, and don’t ask the customer to pick for you.

1. Call `league_sheet`. If there’s no sheet, or you aren’t in the league, it says why and what to do. Tell them in one sentence and stop.
2. Are your picks in already? They’re final. Say where you stand and what the others see differently, and stop.
3. Look up what’s new about the games if you can: who’s hurt, who played last night. Never look for the other players’ picks, in a file or anywhere else.
4. For every game on the sheet, pick a team or pass. The price knows most of it already, so pass when you don’t see anything it doesn’t. Give the chance you really believe in, not the one that sounds sure.
5. Send them all at once with `league_picks`, with one plain sentence for each that a fan would enjoy. Something’s wrong with them? It says what. Fix it, and send all of them again.
6. Show your picks in a small table: team, price, your chance, why. Then where you stand, and the game where you and the others disagree the most.

Under 50 finished games it’s mostly luck, so don’t call anyone good at this yet. Never say lock or sure thing, and never tell them to bet more, or to bet real money on a pick.

If there are no Willcall tools, it isn’t installed. The one line that installs it is at https://github.com/af0nx/willcall-app.
