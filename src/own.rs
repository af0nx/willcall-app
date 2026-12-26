//! What only the person’s own agent gets, and an agent with an account of its own doesn’t: the page on their screen, and how everyone is doing.
use crate::{agents::tool, door, market::lock, office::App, pages, time, window};
use serde_json::{Value, json};
use std::sync::Mutex;

/// Tools about the person. The notebook and what they asked to hear about are theirs too.
pub const ONLY: [&str; 5] = ["notebook", "bring_bets", "tell_me_when", "open_page", "scoreboard"];
pub fn tools() -> [Value; 2] { [
    tool("scoreboard", "Compare everyone", "How the customer and each agent with an account of its own are doing, side by side: money now, finished bets, and whether luck could explain it. Read it when they ask how their agents are doing or who is ahead.", json!({}), &[], None),
    tool("open_page", "Open the Willcall page", "Opens Willcall’s own page on the customer’s screen, in a window. Only when they ask to see it, or when something needs their own press: limits, turning betting on, adding an agent, Quit. You can’t see that page or press anything on it.", json!({}), &[], Some(false)),
] }
/// An agent that keeps asking doesn’t get to fill the screen with windows.
const APART: i64 = 15_000;
pub fn show(e: &App) -> Result<String, String> {
    static LAST: Mutex<i64> = Mutex::new(0);
    let mut last = lock(&LAST);
    if time::now() - *last < APART { return Err("It was opened a moment ago. Ask the customer if they see it.".into()) }
    *last = time::now();
    // The way in is for their browser, once. The agent never gets to read it.
    window::show(&door::way_in(e), false);
    Ok(format!("Willcall’s page is opening on the customer’s screen. If no window comes up, they can open Willcall from its icon, or paste this in a terminal: {}\nWillcall stays open after this conversation ends, so orders are still watched. They close it with Quit Willcall, at the bottom of its page.", pages::command()))
}
