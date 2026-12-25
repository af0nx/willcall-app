//! “Tell me when Hornets cost 38¢ or less.” It looks at the lists of prices every account shares, once a minute, and buys nothing.
use crate::{agents, market::{EPS, Event, Line, cat, lock}, office::{App, Out, Press, read, say, write}, orders::{Target, cents}, pages::stranger, passkey::secret, time};
use axum::{Json, Router, extract::{Path, State}, http::HeaderMap, response::{IntoResponse, Response}, routing::{get, post}};
use maud::{Html, html};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Mutex};

const FILE: &str = "alerts.json";
const MOST: usize = 20;
/// `hit`: what it cost when it got there, and when that was.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Wish { id: String, #[serde(flatten)] to: Target, price: f64, /* the agent that asked. Empty: the person did */ by: String, #[serde(default)] hit: Option<(f64, i64)> }
#[derive(Default)]
pub struct Alerts(Mutex<Vec<Wish>>);
/// What this side costs right now, before the fee.
fn ask(l: &Line, long: bool) -> Option<f64> { if long { l.ask } else { l.bid.map(|b| 1.0 - b) } }
fn there(cost: f64, price: f64) -> bool { cost <= price + EPS }
impl Wish {
    fn says(&self) -> String { match self.hit { Some((p, at)) => format!("{} cost {} at {}. You asked for {} or less.", self.to.full(), cents(p), time::clock(at), cents(self.price)), None => format!("{} at {} or less", self.to.full(), cents(self.price)) } }
    /// One more look. False: the market is over or gone, so there's nothing left to wait for.
    fn see(&mut self, l: &[Event], now: i64) -> bool {
        if self.hit.is_some() { return true }
        let Some((ev, l)) = l.iter().find(|e| e.id == self.to.event).and_then(|e| Some((e, e.lines.iter().find(|l| l.slug == self.to.slug)?))) else { return false };
        if ev.over() { return false }
        if let Some(p) = ask(l, self.to.long).filter(|p| there(*p, self.price)) { self.hit = Some((p, now)) }
        true
    }
}
impl Alerts {
    pub fn load(&self) -> Result<(), String> { *lock(&self.0) = read(FILE)?.unwrap_or_default(); Ok(()) }
    fn all(&self) -> Vec<Wish> { lock(&self.0).clone() }
    fn change(&self, f: impl FnOnce(&mut Vec<Wish>) -> Result<(), String>) -> Result<(), String> {
        let mut l = lock(&self.0);
        let mut new = l.clone();
        f(&mut new)?;
        let b = |l: &[Wish]| serde_json::to_vec(l).unwrap_or_default();
        if b(&new) != b(&l) { tokio::task::block_in_place(|| write(FILE, &b(&new))).map_err(|_| "We couldn’t write that to disk, so nothing changed.")?; *l = new }
        Ok(())
    }
    fn put(&self, w: Wish) -> Result<(), String> { self.change(|l| {
        if l.iter().any(|x| x.hit.is_none() && x.to.slug == w.to.slug && x.to.long == w.to.long && (x.price - w.price).abs() < EPS) { return Err("Willcall is already watching for that.".into()) }
        if l.len() >= MOST { return Err(format!("{MOST} at a time is the most. Remove one first.")) }
        l.insert(0, w);
        Ok(())
    }) }
}
pub fn start(e: &App) { let e = e.clone(); tokio::spawn(async move { loop {
    for c in e.alerts.all().iter().filter(|w| w.hit.is_none()).map(|w| w.to.cat.clone()).collect::<BTreeSet<_>>().iter().filter_map(|c| cat(c)) {
        // A list that doesn't come says nothing about its markets. An empty one could be a moment's trouble too.
        if let Ok(l) = e.m.events(c).await && !l.is_empty() { let now = time::now(); let _ = e.alerts.change(|a| { a.retain_mut(|w| w.to.cat != c.id || w.see(&l, now)); Ok(()) }); }
    }
    tokio::time::sleep(e.m.secs(10.0)).await
} }); }
/// Only what's in a list, because nothing else is looked at.
fn wish(ev: &Event, l: &Line, long: bool, price: f64, by: &str) -> Result<Wish, String> {
    let to = Target::new(ev, l, long);
    if !(0.01 - EPS..=0.99 + EPS).contains(&price) { return Err("The price goes from 1¢ to 99¢. For 38¢, write 38.".into()) }
    if !l.lines_up() { return Err("Willcall watches who wins, and not spreads or totals.".into()) }
    if ev.over() { return Err("That game is over.".into()) }
    if let Some(p) = ask(l, long).filter(|p| there(*p, price)) { return Err(format!("{} cost {} already.", to.full(), cents(p))) }
    Ok(Wish { id: secret()[..12].into(), to, price, by: by.into(), hit: None })
}

/* ---------- buttons ---------- */
type St = State<App>;
#[derive(Deserialize)]
struct New { cat: String, event: String, slug: String, side: String, price: f64 }
async fn add(State(e): St, _: Press, Json(b): Json<New>) -> Out {
    let (ev, l) = e.target(&b.cat, &b.event, &b.slug).await?;
    let w = wish(&ev, &l, b.side != "short", b.price, "")?;
    let t = w.says();
    e.alerts.put(w)?;
    say(format!("Willcall tells you when it sees {t}. Keep it running, with a page open."))
}
async fn remove(State(e): St, _: Press, Path(id): Path<String>) -> Out { e.alerts.change(|l| { l.retain(|w| w.id != id); Ok(()) })?; Ok(Json(json!({})).into_response()) }
/// What every open page asks for now and then.
async fn hits(State(e): St, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    Json(e.alerts.all().iter().filter(|w| w.hit.is_some()).map(|w| json!({ "id": w.id, "text": w.says(), "go": format!("/market/{}/{}/{}", w.to.cat, w.to.event, w.to.slug) })).collect::<Vec<_>>()).into_response()
}
pub fn routes() -> Router<App> { Router::new().route("/told", get(hits)).route("/api/alerts", post(add)).route("/api/alerts/{id}/remove", post(remove)) }

/* ---------- what an agent can do ---------- */
/// Read them, or ask for one more. Only the person takes one away.
pub async fn tool(e: &App, by: &str, a: &Value) -> Result<String, String> {
    if a["market"].is_null() {
        let l = e.alerts.all();
        if l.is_empty() { return Ok("Willcall isn’t watching any price for the customer.".into()) }
        return Ok(l.iter().map(|w| format!("- {}{} ({}){}", if w.hit.is_some() { "" } else { "Watching for " }, w.says(), w.to.title, if w.by.is_empty() { String::new() } else { format!(", asked by {}", w.by) })).collect::<Vec<_>>().join("\n"))
    }
    let (ev, l, long) = agents::side(e, a).await?;
    let price = agents::number(&a["price_cents"]).ok_or("Missing: price_cents, like 38 for 38¢.")? / 100.0;
    let w = wish(&ev, &l, long, price, if by.trim().is_empty() { "An agent" } else { by })?;
    let t = w.says();
    e.alerts.put(w)?;
    Ok(format!("Willcall tells the customer when it sees {t}. It looks about once a minute, only while it’s open, and buys nothing."))
}

/* ---------- pages ---------- */
fn list(l: &[Wish], title: bool) -> Html { html! { ul.list { @for w in l { li.split { span { "Waiting for " (w.says()) @if title { " " span.mut.sm { (w.to.title) } } @if !w.by.is_empty() { span.sm.mut { ". An agent asked, “" (w.by) "”" } } } button.btn.small type="button" data-do={ "/api/alerts/" (w.id) "/remove" } { "Remove" span.sr { " " (w.says()) } } } } } } }
/// On a market's page.
pub fn here(e: &App, ev: &Event, l: &Line) -> Html {
    if !l.lines_up() || ev.over() { return html! {} }
    let have: Vec<Wish> = e.alerts.all().into_iter().filter(|w| w.hit.is_none() && w.to.slug == l.slug).collect();
    html! { details.fold #when open[!have.is_empty()] { summary { "Tell me when it costs less" } div.stack { p { "Willcall looks about once a minute while it’s open, and tells you at the top of its pages. It buys nothing." }
        form.row data-do="/api/alerts" data-notify data-clear data-body=(json!({ "cat": ev.cat, "event": ev.id, "slug": l.slug })) {
            label { "Which side" select data-j="side" { option value="long" { (Target::new(ev, l, true).pick) } option value="short" { (Target::new(ev, l, false).pick) } } }
            label { "Costs this or less" span.unit.after { i { "¢" } input data-j="price:cents" inputmode="decimal" autocomplete="off" required placeholder=(ask(l, true).map_or("38".into(), |p| cents((p - 0.02).max(0.01)).replace('¢', ""))); } }
            button.btn type="submit" { "Tell me" } }
        @if !have.is_empty() { (list(&have, false)) } } } }
}
/// All of them, under the markets.
pub fn all(e: &App) -> Html { let l: Vec<Wish> = e.alerts.all().into_iter().filter(|w| w.hit.is_none()).collect(); html! { @if !l.is_empty() { section.stack { h2 { "Prices you’re waiting for" } (list(&l, true)) } } } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::Team;
    fn game(bid: f64, ask: f64, period: Option<&str>) -> Event { let t = |n: &str| Team { name: n.into(), team: Some(n.into()), ..Team::default() }; Event { id: "g".into(), title: "Hornets at Magic".into(), cat: "nba", league: "nba".into(), start: 0, end: None, game: true, score: None, period: period.map(Into::into), lines: vec![Line { slug: "aec-g".into(), name: String::new(), bid: Some(bid), ask: Some(ask), fee: 0.11, tick: 0.01, desc: String::new(), long: t("Hornets"), short: t("Magic") }] } }
    #[test]
    fn it_speaks_when_the_side_can_be_bought_at_that_price() {
        let (e, l) = (game(0.39, 0.40, None), game(0.39, 0.40, None).lines.remove(0));
        let mut w = wish(&e, &l, true, 0.38, "").unwrap();
        // Buyers at 38¢ aren't enough: someone has to sell there.
        assert!(w.see(&[game(0.38, 0.39, None)], 1) && w.hit.is_none());
        assert!(w.see(&[game(0.36, 0.37, None)], 2) && w.hit == Some((0.37, 2)));
        // Once it's been there, it stays said, even when the game is over.
        assert!(w.see(&[], 3) && w.hit == Some((0.37, 2)));
        // The other side costs what buyers of this one leave.
        let mut s = wish(&e, &l, false, 0.58, "").unwrap();
        assert!(s.see(&[game(0.41, 0.42, None)], 1) && s.hit.is_none() && s.see(&[game(0.42, 0.43, None)], 1) && s.hit.is_some_and(|h| (h.0 - 0.58).abs() < 1e-9));
        assert!(wish(&e, &l, true, 0.40, "").unwrap_err().contains("already") && wish(&e, &l, true, 38.0, "").is_err() && wish(&game(0.3, 0.4, Some("Final")), &l, true, 0.2, "").is_err());
        let mut w = wish(&e, &l, true, 0.2, "").unwrap();
        assert!(!w.see(&[game(0.1, 0.11, Some("Final"))], 1) && !w.see(&[], 1) && w.hit.is_none());
    }
}
