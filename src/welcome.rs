//! What someone sees first. The first time, games to pick from right there. Every other time, how things ended while they weren't looking.
//! And what's wrong with this computer or the connection, before they have to guess it.
use crate::{market::{CATS, Event, Line, cat, lock}, office::{App, Out, Press, read, write}, orders::{Real, cents, count, money}, pages::{gain, stamp}, place, time};
use axum::{Json, extract::State, response::{IntoResponse, Response}};
use maud::{Html, html};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{future::Future, time::Duration};

/// Whatever takes longer goes on by itself, and the page says that it's slow instead of staying white.
pub async fn patient<T: Send + 'static>(f: impl Future<Output = T> + Send + 'static) -> Option<T> { tokio::time::timeout(Duration::from_secs(4), tokio::spawn(f)).await.ok()?.ok() }
pub const SLOW: &str = "Polymarket is slow to answer right now. This page keeps trying.";
pub const AWAY: &str = "We can’t get Polymarket’s prices right now. Check that this computer is online. If it is, Polymarket may be down for a moment. This page keeps trying.";

/* ---------- the first bet ---------- */
/// What the buttons of the first page bet.
const TASTE: f64 = 20.0;
/// Both sides can still win, and someone sells each of them.
fn alive(l: &Line) -> bool { let ok = |p: f64| (0.05..=0.95).contains(&p); l.ask.is_some_and(ok) && l.bid.is_some_and(ok) }
/// The next few games, soonest first. Whatever is being played comes before them, and ends sooner.
fn next(mut l: Vec<Event>) -> Vec<Event> { l.retain(|e| e.game && !e.over() && e.lines.first().is_some_and(alive)); l.sort_by_key(|e| e.start); l.truncate(4); l }
async fn all(e: App) -> Result<Vec<Event>, ()> {
    let mut set = tokio::task::JoinSet::new();
    for c in CATS.iter().filter(|c| !c.leagues.is_empty()) { let m = e.m.clone(); set.spawn(async move { m.events(cat(c.id).expect("ours")).await }); }
    let got = set.join_all().await;
    if got.iter().all(Result::is_err) { return Err(()) }
    Ok(next(got.into_iter().flatten().flat_map(|l| l.to_vec()).collect()))
}
/// One press goes to the exact cost, and the next one bets.
fn pick(ev: &Event, l: &Line, long: bool, usd: f64) -> Option<Html> {
    let (team, p) = if long { (&l.long, l.ask?) } else { (&l.short, 1.0 - l.bid?) };
    let pays = usd / (p + l.fee * p * (1.0 - p));
    Some(html! { button.btn.choice type="button" data-do="/api/order" data-body=(json!({ "cat": ev.cat, "event": ev.id, "slug": l.slug, "long": long, "how": "now", "usd": usd })) { b { (team.name) " " (cents(p)) } span.sm { (money(usd)) " pays about " (money(pays.round())) } } })
}
/// For someone with nothing to wait for. `new`: they never bet here.
pub async fn games(e: &App, a: &Real, new: bool, now: i64) -> Html {
    let (l, usd) = (patient(all(e.clone())).await, a.limits.map_or(TASTE, |l| l.order.min(TASTE)));
    html! { section.stack { div { h2 { (if new { "Who wins?" } else { "Your next bet" }) } @if matches!(&l, Some(Ok(l)) if !l.is_empty()) { p { "Pick a team to bet " (money(usd)) " of made-up money at the real price. You see the exact cost before you say yes." } } }
        @match &l {
            None => p.note { (SLOW) },
            Some(Err(())) => p.note { (AWAY) },
            Some(Ok(l)) if l.is_empty() => p { "No games are open for bets right now. There’s more than sports: " a href="/markets?cat=politics" { "politics" } ", " a href="/markets?cat=climate" { "weather" } ", " a href="/markets?cat=crypto" { "crypto" } " or " a href="/markets?cat=culture" { "culture" } "." },
            Some(Ok(l)) => { ul.list.games { @for ev in l { li { div { b { (ev.title) } span.sm.mut { br; (if ev.start > now { time::when(ev.start, now) } else { "Playing now".into() }) } } @for long in [true, false] { @if let Some(x) = pick(ev, &ev.lines[0], long, usd) { (x) } } } } } p.sm.mut { "Prices move, so the next page says exactly what you’d pay." } },
        }
        p { a href="/markets" { "All games and markets" } }
    }
    @if new { section.stack { div { h2 { "Already bet on Polymarket?" } p { "Write your own bets down, and see what they really make after fees, if you buy at good prices, and how much is luck. Willcall can’t touch them." } } div { a.btn href="/notebook" { "Open your notebook" } } }
    section.stack { h2 { "Or let someone else bet" } div.side-by {
        (crate::table::invite(e))
        div.stack.tight { h3.mid { "Your agents" } p { "Give Claude, Codex or your own script $10,000 each, and see who does best." } div { a.btn href="/agents" { "Connect an agent" } } }
        div.stack.tight { h3.mid { "A maker" } p { "It waits in line for a better price, and moves your order while the market moves. One comes with the app, and yours can be twenty lines of code." } div { a.btn href="/makers" { "See how" } } }
    } } } }
}

/* ---------- coming back ---------- */
const FILE: &str = "seen.json";
/// Until when they said they've seen everything.
#[derive(Serialize, Deserialize, Default, Clone, Copy)]
struct Seen { at: i64 }
fn seen() -> i64 { read::<Seen>(FILE).ok().flatten().unwrap_or_default().at }
pub async fn got_it(State(_): State<App>, _: Press) -> Out {
    write(FILE, &serde_json::to_vec(&Seen { at: time::now() }).unwrap_or_default()).map_err(|_| crate::office::no("We couldn’t write that to disk, so nothing changed."))?;
    Ok(Json(json!({})).into_response())
}
/// The title of the page, and everything that ended since. None: nothing did.
struct News { title: String, body: Html }
/// How one bet ended, in a word.
fn how(paid: f64) -> &'static str { if paid > 0.995 { "won" } else if paid < 0.005 { "lost" } else { "ended" } }
fn signed(x: f64) -> String { format!("{}{}", if x > 0.004 { "+" } else { "" }, money(x)) }
fn news(a: &Real, notes: &[crate::results::Past], others: &[(String, String, Real)], since: i64, now: i64) -> Option<News> {
    // What they sold themselves is no news.
    let over = |a: &Real| a.history.past.iter().rev().filter(|p| p.end > since && p.paid.is_some()).cloned().collect::<Vec<_>>();
    let l = over(a);
    // Neither is an order they took out.
    let line: Vec<_> = a.orders.iter().filter(|o| o.waits() && o.end.is_some_and(|t| t > since) && (o.got.shares > 0.005 || !o.quit.as_deref().is_some_and(|q| q.starts_with("You ")))).collect();
    let rest: Vec<_> = others.iter().map(|(id, name, a)| (id, name, over(a))).filter(|x| !x.2.is_empty()).collect();
    if l.is_empty() && line.is_empty() && rest.is_empty() && notes.is_empty() { return None }
    let made: f64 = l.iter().map(|p| p.tale.made()).sum();
    let title = match l.as_slice() { [] => "Since you last looked".into(), [p] => format!("{} {}: {}", p.pick, how(p.paid.unwrap_or(0.0)), signed(made)), _ => format!("{} bets ended: {}", l.len(), signed(made)) };
    Some(News { title, body: html! { section.tint.stack aria-label="Since you last looked" {
        ul.list { @for p in l.iter().take(6) { li.split { div { b { (p.pick) " " (how(p.paid.unwrap_or(0.0))) } " " span.mut.sm { (p.title) ", " (stamp(p.end, now)) } p.sm { "Your " (count(p.tale.shares)) " shares cost " (money(p.tale.spent)) " and paid " (money(p.tale.back)) "." } } b.nb { (gain(p.tale.made())) } } }
            @for o in line.iter().take(6) { li { b { (o.to.pick) } " " span.mut.sm { (o.to.title) ", in line" } p.sm { (o.note) } } }
            @for p in notes.iter().rev().take(6) { li.split { div { b { (p.pick) " " (how(p.paid.unwrap_or(0.0))) } " " span.mut.sm { (p.title) ", real money from " a href="/notebook" { "your notebook" } } p.sm { "Your " (count(p.tale.shares)) " shares cost " (money(p.tale.spent)) " and paid " (money(p.tale.back)) "." } } b.nb { (gain(p.tale.made())) } } }
            @for (id, name, l) in &rest { @let made: f64 = l.iter().map(|p| p.tale.made()).sum(); li.split { div { b { (name) } p.sm { (l.len()) (if l.len() == 1 { " bet" } else { " bets" }) " ended. " a href={ "/results/" (id) } { "See them" } } } b.nb { (gain(made)) } } } }
        @if l.len() > 6 || line.len() > 6 { p.sm { "The rest are in " a href="/results" { "your results" } "." } }
        div { button.btn.small type="button" data-do="/api/seen" { "Got it" } }
    } } })
}
/// `Practice`, or what happened since they last pressed “Got it”.
pub fn back(e: &App, a: &Real, now: i64) -> (String, Html) {
    let seats = lock(&e.players).seats.clone();
    let others: Vec<_> = seats.iter().map(|(p, a)| (p.id.clone(), p.name.clone(), a.see())).collect();
    news(a, &e.notes.ended(seen()), &others, seen(), now).map_or(("Practice".into(), html! {}), |n| (n.title, n.body))
}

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
    use crate::{orders::Clock, results::{Past, Tale}};
    const NOW: i64 = 1_798_045_200_000;
    fn account(ends: &[(i64, Option<f64>, f64)]) -> Real {
        let mut a = Real::practice(10_000.0, Clock { now: NOW, pace: 1.0 });
        for (i, (end, paid, back)) in ends.iter().enumerate() { a.history.end(Past { cat: "nba".into(), event: format!("g{i}"), slug: format!("s{i}"), title: "Hornets at Magic".into(), pick: "Hornets".into(), at: NOW, end: *end, paid: *paid, tale: Tale { shares: 100.0, spent: 40.0, back: *back, ..Tale::default() } }) }
        a
    }
    #[test]
    fn last_night_comes_first() {
        let title = |a: &Real, since| news(a, &[], &[], since, NOW).map(|n| n.title);
        assert_eq!(title(&account(&[(NOW + 5, Some(1.0), 100.0)]), NOW).as_deref(), Some("Hornets won: +$60"));
        assert_eq!(title(&account(&[(NOW + 5, Some(0.0), 0.0)]), NOW).as_deref(), Some("Hornets lost: −$40"));
        assert_eq!(title(&account(&[(NOW + 5, Some(0.0), 0.0), (NOW + 6, Some(1.0), 100.0)]), NOW).as_deref(), Some("2 bets ended: +$20"));
        // Seen already, and what they cashed out themselves.
        assert_eq!((title(&account(&[(NOW - 5, Some(1.0), 100.0)]), NOW), title(&account(&[(NOW + 5, None, 60.0)]), NOW)), (None, None));
        // An agent's bets don't count as theirs.
        let n = news(&account(&[]), &[], &[("scout".into(), "Scout".into(), account(&[(NOW + 5, Some(1.0), 100.0)]))], NOW, NOW).unwrap();
        assert!(n.title == "Since you last looked" && n.body.into_string().contains("/results/scout"));
    }
    #[test]
    fn a_wrong_clock_is_said_in_words() {
        assert!(wrong(90_000, false).is_empty() && wrong(-90_000, false).is_empty());
        assert!(wrong(3 * 3_600_000, false)[0].starts_with("This computer’s clock is 3 h ahead.") && wrong(-600_000, false)[0].contains("10 min behind"));
        assert!(wrong(0, true)[0].contains("disk isn’t full"));
    }
}
