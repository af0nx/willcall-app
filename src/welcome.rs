//! What's wrong with this computer or the connection, said before they have to guess it, and pages that have to wait.
use crate::{office::App, place, time};
use axum::response::Response;
use maud::{Html, html};
use std::{future::Future, time::Duration};

/// Whatever takes longer goes on by itself, and the page says that it's slow instead of staying white.
pub async fn patient<T: Send + 'static>(f: impl Future<Output = T> + Send + 'static) -> Option<T> { tokio::time::timeout(Duration::from_secs(4), tokio::spawn(f)).await.ok()?.ok() }
pub const SLOW: &str = "Polymarket is slow to answer right now. This page keeps trying.";
pub const AWAY: &str = "We can’t get Polymarket’s prices right now. Check that this computer is online. If it is, Polymarket may be down for a moment. This page keeps trying.";

/* ---------- when something is wrong ---------- */
/// In words, and what to do about it. `off`: how far ahead this computer's clock is.
fn wrong(off: i64, stuck: bool) -> Vec<String> {
    let mut l = vec![];
    if off.abs() > 120_000 { l.push(format!("This computer’s clock is {} {}. Games can show at the wrong time, and orders can leave the line too {}. Set the clock to automatic in your computer’s settings.", time::span(off.abs()), if off > 0 { "ahead" } else { "behind" }, if off > 0 { "early" } else { "late" })) }
    if stuck { l.push(format!("Willcall can’t save in its folder, so new bets don’t go in. Check that the disk isn’t full, and that you can write in {}.", place::folder().display())) }
    l
}
pub fn trouble(e: &App) -> Html { html! { @for t in wrong(e.m.off(), e.stuck()) { p.note.down role="alert" { (t) } } } }

/* ---------- a page that has to wait ---------- */
/// A page of the app that needs prices and hasn't got them yet. It loads again by itself.
pub fn waiting(title: &str, text: &str) -> Response { crate::pages::shell(title, "markets", 3, html! { div.stack { h1 { (title) } p { (text) } div.row { a.btn href="/" { "Your account" } } } }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wrong_clock_is_said_in_words() {
        assert!(wrong(90_000, false).is_empty() && wrong(-90_000, false).is_empty());
        assert!(wrong(3 * 3_600_000, false)[0].starts_with("This computer’s clock is 3 h ahead.") && wrong(-600_000, false)[0].contains("10 min behind"));
        assert!(wrong(0, true)[0].contains("disk isn’t full"));
    }
}
