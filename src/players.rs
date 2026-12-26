//! Agents with a practice account of their own, so they can be compared. The person sees and runs all of them. Each agent has one secret, and it opens one account.
//! With a real account none of this exists.
use crate::{market::{clean, lock}, office::{App, Out, Press, no, read, say, write}, orders::Limits, passkey::secret, pages, place, time};
use axum::{Json, Router, extract::{Path, State}, http::HeaderMap, response::Response, routing::{get, post}};
use maud::{Html, html};
use serde::{Deserialize, Serialize};
use serde_json::json;

const FILE: &str = "agents.json";
/// Requests for prices are shared by everyone, and with more than this each would see too little.
const MOST: usize = 10;
#[derive(Serialize, Deserialize, Clone)]
pub struct Player { pub id: String, pub name: String, secret: String, pub at: i64 }
/// `again`: accounts with finished bets that were started over or removed. Whoever keeps trying until one looks good has to know that luck helped.
#[derive(Serialize, Deserialize, Clone, Default)]
struct List { list: Vec<Player>, #[serde(default)] again: usize }
#[derive(Default)]
pub struct Players { pub seats: Vec<(Player, App)>, pub again: usize }
fn folder(id: &str) -> String { format!("agents/{id}/") }

impl Players {
    pub fn open(e: &App) -> Result<Players, String> {
        let l: List = read(FILE)?.unwrap_or_default();
        let seats = l.list.into_iter().map(|p| { make(&p.id).map_err(|x| x.to_string())?; Ok((p.clone(), e.seat(&p.name, &folder(&p.id), p.secret.clone())?)) }).collect::<Result<_, String>>()?;
        Ok(Players { seats, again: l.again })
    }
    pub fn find(&self, id: &str) -> Option<(Player, App)> { self.seats.iter().find(|x| x.0.id == id).cloned() }
}
/// Only this person can look inside, like everything else of ours.
fn make(id: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(place::folder().join(folder(id)))?;
    #[cfg(unix)]
    for d in ["agents", &folder(id)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(place::folder().join(d), std::fs::Permissions::from_mode(0o700))?; }
    Ok(())
}
fn keep(p: &Players) -> Out<()> { write(FILE, &serde_json::to_vec(&List { list: p.seats.iter().map(|x| x.0.clone()).collect(), again: p.again }).unwrap_or_default()).map_err(|_| no("We couldn’t write that to disk, so nothing changed.")) }
/// One more account that was tried and given up.
pub fn again(e: &App) { let mut p = lock(&e.players); p.again += 1; let _ = keep(&p); }
/// The secret of one agent, for `willcall mcp --as`.
pub fn key(id: &str) -> Option<String> { read::<List>(FILE).ok()??.list.into_iter().find(|p| p.id == id).map(|p| p.secret) }
/// The person's own, and names Windows keeps for itself, where a folder can't have them.
const NOT: [&str; 23] = ["you", "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];
/// A name people can type in a command: Claude Opus is claude-opus. `you` is the person's own account.
pub fn plain(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let s = name.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let s = if s.is_empty() { "agent".into() } else { s };
    std::iter::once(s.clone()).chain((2..).map(|i| format!("{s}-{i}"))).find(|x| !NOT.contains(&x.as_str()) && !taken(x)).expect("numbers don’t end")
}

/* ---------- buttons ---------- */
type St = State<App>;
#[derive(Deserialize)]
struct New { name: String }
async fn add(State(e): St, _: Press, Json(b): Json<New>) -> Out {
    let name = clean(&b.name);
    if name.is_empty() || name.chars().count() > 30 { return Err(no("Give it a name of up to 30 letters.")) }
    let mut p = lock(&e.players);
    if p.seats.len() >= MOST { return Err(no("Ten agents at most. Remove one first.")) }
    if p.seats.iter().any(|x| x.0.name.to_lowercase() == name.to_lowercase()) || ["you", "your account"].contains(&name.to_lowercase().as_str()) { return Err(no("That name is taken. Pick another one.")) }
    // A folder left behind by a crash is never opened as someone else's account.
    let id = plain(&name, |x| p.seats.iter().any(|s| s.0.id == x) || place::folder().join(folder(x)).exists());
    make(&id).map_err(|_| no("We couldn’t write that to disk, so nothing changed."))?;
    let new = Player { id: id.clone(), name, secret: secret(), at: time::now() };
    let a = e.seat(&new.name, &folder(&id), new.secret.clone())?;
    p.seats.push((new, a.clone()));
    if let Err(x) = keep(&p) { p.seats.pop(); return Err(x) }
    a.start();
    Ok(axum::response::IntoResponse::into_response(Json(json!({ "go": format!("/agents/{id}") }))))
}
fn one(e: &App, id: &str) -> Out<(Player, App)> { lock(&e.players).find(id).ok_or_else(|| no("That agent isn’t here anymore.")) }
async fn pause(State(e): St, _: Press, Path(id): Path<String>) -> Out { let (p, a) = one(&e, &id)?; a.halt("You paused this agent."); say(format!("{} is paused. Its orders are leaving the line, and its bets stay.", p.name)) }
async fn on(State(e): St, _: Press, Path(id): Path<String>) -> Out { let (p, a) = one(&e, &id)?; a.resume()?; say(format!("{} can bet again.", p.name)) }
async fn limits(State(e): St, _: Press, Path(id): Path<String>, Json(l): Json<Limits>) -> Out { let (p, a) = one(&e, &id)?; a.allow(l)?; say(format!("Saved. {} has to keep these from now on.", p.name)) }
async fn reset(State(e): St, _: Press, Path(id): Path<String>) -> Out {
    let (p, a) = one(&e, &id)?;
    let tried = a.see().history.n > 0;
    a.start_over().await?;
    if tried { again(&e) }
    say(format!("{} is back at the start.", p.name))
}
async fn renew(State(e): St, _: Press, Path(id): Path<String>) -> Out {
    let mut p = lock(&e.players);
    let Some(i) = p.seats.iter().position(|x| x.0.id == id) else { return Err(no("That agent isn’t here anymore.")) };
    let old = std::mem::replace(&mut p.seats[i].0.secret, secret());
    if let Err(x) = keep(&p) { p.seats[i].0.secret = old; return Err(x) }
    lock(&p.seats[i].1.local).agent = p.seats[i].0.secret.clone();
    say("Done. Whoever uses the old secret can’t get in anymore. An agent connected with the command keeps working.")
}
async fn remove(State(e): St, _: Press, Path(id): Path<String>) -> Out {
    let (p, a) = {
        let mut l = lock(&e.players);
        let Some(i) = l.seats.iter().position(|x| x.0.id == id) else { return Err(no("That agent isn’t here anymore.")) };
        let (x, was) = (l.seats.remove(i), l.again);
        l.again += (x.1.see().history.n > 0) as usize;
        // Off the list first: from here on its secret opens nothing, even after a crash.
        if let Err(why) = keep(&l) { l.seats.insert(i, x); l.again = was; return Err(why) }
        x
    };
    e.league.gone(&p.id);
    a.retire().await;
    let _ = std::fs::remove_dir_all(place::folder().join(folder(&p.id)));
    Ok(axum::response::IntoResponse::into_response(Json(json!({ "say": format!("{} is gone, and so is its account.", p.name), "go": "/scores" }))))
}

/* ---------- pages ---------- */
/// Name one more. `all`: also the ones there are.
pub fn invite(e: &App, all: bool) -> Html {
    let l: Vec<(Player, App)> = lock(&e.players).seats.clone();
    html! { section.stack { div { h2 { "Let them compete" } p { "Each agent gets $10,000 of made-up money, limits of its own and the same real prices. It can’t see or touch the other accounts, or yours." } }
        @if all && !l.is_empty() { ul.list { @for (p, a) in &l { li.split { span.side { (crate::tonight::portrait(&p.id, &a.see()).svg("")) b.nm { (p.name) } } span.nb { a href={ "/agents/" (p.id) } { "Connect or change" } " · " a href={ "/results/" (p.id) } { "Results" } } } } } p { a href="/scores" { "See the scoreboard" } } }
        @if l.len() < MOST { form.row data-do="/api/agents" { label.grow { "Name of the agent" input data-j="name" required maxlength="30" autocomplete="off" placeholder="Claude, or my-script"; } button.btn.go type="submit" { "Give it an account" } } } @else { p.sm.mut { "Ten is the most. Remove one to add another." } }
    } }
}
/// How to connect one of them, and everything the person can change about it.
async fn page(State(e): St, h: HeaderMap, Path(id): Path<String>) -> Response {
    if !e.known(&h) { return pages::stranger() }
    let Ok((p, a)) = one(&e, &id) else { return pages::oops("That agent isn’t here anymore", "You can add a new one under Your agents.") };
    let (acc, to) = (a.see(), |what: &str| format!("/api/agents/{}/{what}", p.id));
    pages::shell(&p.name, "agents", 0, html! { div.stack.wide {
        div.side { (crate::tonight::portrait(&p.id, &acc).svg("big")) div { h1 { "Connect " (p.name) } p { "It bets with its own $10,000 of made-up money. Pick the way that fits, and only one." } } }
        div.cols {
            div.stack.wide { (pages::ways(&p.id, &p.secret, &to("secret"))) }
            div.stack.wide {
                section.tint.stack { h2 { "One agent, one line" } p { "An agent with two of these lines can use both accounts. If it’s already connected to yours, take that connection out of it first." } p.sm { "In Claude Code that’s " code { "claude mcp remove willcall" } "." } }
                section.stack { h2 { "Try telling it" } p { "“You have your own practice account in Willcall. Look for bets you believe in, make up to five a day, and say why in one sentence each time. Look at your results first.”" } p { a href={ "/results/" (p.id) } { "See how it’s doing" } } }
                section.stack { h2 { "Its limits" } (pages::limits(&acc, false, &to("limits"))) }
                section.stack { h2 { "Its account" }
                    div.row { @if acc.on { button.btn.small type="button" data-do=(to("pause")) { "Pause" } } @else { button.btn.small.go type="button" data-do=(to("on")) { "Let it bet again" } }
                        button.btn.small type="button" data-do=(to("reset")) data-ask={ "Start " (p.name) " over with $10,000? Its bets and results are deleted. The scoreboard remembers that there was a try before." } { "Start over" }
                        button.btn.small.stop type="button" data-do=(to("remove")) data-ask={ "Remove " (p.name) "? Its account and results are deleted, and its connection stops working." } { "Remove" } }
                    @if !acc.on { p.sm.mut { "Betting is off for this agent." } }
                }
            }
        }
    } })
}
pub fn routes() -> Router<App> {
    Router::new().route("/agents/{id}", get(page)).route("/api/agents", post(add)).route("/api/agents/{id}/pause", post(pause)).route("/api/agents/{id}/on", post(on)).route("/api/agents/{id}/limits", post(limits))
        .route("/api/agents/{id}/reset", post(reset)).route("/api/agents/{id}/secret", post(renew)).route("/api/agents/{id}/remove", post(remove))
}

#[cfg(test)]
mod tests {
    use super::plain;
    #[test]
    fn a_name_can_be_typed_and_is_never_a_way_out_of_the_folder() {
        let n = |s: &str| plain(s, |x| ["claude", "claude-2"].contains(&x));
        assert_eq!([n("Con"), n("console")], ["con-2", "console"].map(String::from));
        assert_eq!([n("Claude Opus"), n("Claude"), n("You"), n("../../x"), n("🤖"), n("Zoë; rm -rf")], ["claude-opus", "claude-3", "you-2", "x", "agent", "zo-rm-rf"].map(String::from));
    }
}
