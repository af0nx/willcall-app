//! The pages, drawn here and opened in the customer's own browser. Every bet says in words if the money is real or made up.
use crate::{agents, faces, makers, market::{CATS, EPS, Event, Line, View, cat}, office::{App, Deal, Idea, What}, orders::{Bet, How, Limits, Note, Order, Real, Target, cents, count, money}, place::{self, NAME}, states, time, tonight, welcome};
use axum::{extract::{Path, Query, State}, http::{HeaderMap, HeaderValue, StatusCode, header}, response::{Html as Web, IntoResponse, Redirect, Response}};
use maud::{DOCTYPE, Html, html};
use serde::Deserialize;
use serde_json::json;

const MARK: &str = r##"<svg viewBox="0 0 48 48" aria-hidden="true"><path fill="currentColor" d="M4 5H44V24L34.5 44L24 26L13.5 44L4 24Z"/><g fill="#5c1029"><circle cx="9.5" cy="13" r="1.9"/><circle cx="16.75" cy="13" r="1.9"/><circle cx="24" cy="13" r="1.9"/><circle cx="31.25" cy="13" r="1.9"/><circle cx="38.5" cy="13" r="1.9"/></g></svg>"##;
const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" rx="9" fill="#5c1029"/><path fill="#ffc94a" d="M9 10H39V24.500L32 38L24 25L16 38L9 24.500Z"/></svg>"##;
const DEVELOPER: &str = "https://polymarket.us/developer";

/// Files the page needs. They're part of the app, so nothing is loaded from anywhere else.
pub async fn file(Path(f): Path<String>) -> Response {
    let (kind, body): (&str, &'static [u8]) = match f.as_str() { "app.css" => ("text/css", include_bytes!("ui/app.css")), "app.js" => ("text/javascript", include_bytes!("ui/app.js")), "league.js" => ("text/javascript", include_bytes!("ui/league.js")), "night.css" => ("text/css", include_bytes!("ui/night.css")), "night.js" => ("text/javascript", include_bytes!("ui/night.js")), "picture.js" => ("text/javascript", include_bytes!("ui/picture.js")), "bets.css" => ("text/css", include_bytes!("ui/bets.css")), "bring.js" => ("text/javascript", include_bytes!("ui/bring.js")), "verdict.js" => ("text/javascript", include_bytes!("ui/verdict.js")), "agent.py" => ("text/plain; charset=utf-8", AGENT.as_bytes()), "maker.py" => ("text/plain; charset=utf-8", SAMPLE.as_bytes()), "display.woff2" => ("font/woff2", include_bytes!("ui/display.woff2")), "text.woff2" => ("font/woff2", include_bytes!("ui/text.woff2")), "icon.svg" => ("image/svg+xml", ICON.as_bytes()), _ => return StatusCode::NOT_FOUND.into_response() };
    ([(header::CONTENT_TYPE, kind)], body).into_response()
}
/// `live`: seconds between looks at what changed, while the page is on screen.
pub fn shell(title: &str, at: &str, live: u32, body: Html) -> Response {
    let play = place::practice();
    let menu = [("/", "home", if play { "Tonight" } else { "Real money" }), ("/markets", "markets", "Markets"), ("/league", "league", "AI league"), ("/scores", "scores", "Scoreboard"), ("/notebook", "notebook", "Notebook"), ("/makers", "makers", "Makers"), ("/agents", "agents", "Your agents")];
    Web(html! { (DOCTYPE) html lang="en" {
        head { meta charset="utf-8"; meta name="viewport" content="width=device-width, initial-scale=1"; meta name="color-scheme" content="light dark"; title { (title) " | " (NAME) } link rel="icon" href="/ui/icon.svg" type="image/svg+xml"; link rel="stylesheet" href="/ui/app.css"; link rel="stylesheet" href="/ui/night.css"; script src="/ui/app.js" type="module" {} }
        body {
            a.skip href="#main" { "Skip to the page" }
            header.bar { a.logo href="/" { (Html::from_already_escaped(MARK.into())) (NAME) } nav aria-label="Main" { @for (to, id, name) in menu.into_iter().filter(|x| play || !["league", "scores", "notebook"].contains(&x.1)) { a href=(to) aria-current=[(id == at).then_some("page")] { (name) } } } (tag()) }
            div #say role="status" aria-live="polite" {}
            @if play { div #told role="status" {} }
            main #main data-live=[(live > 0).then_some(live)] { (body) }
            footer { span { "This page is on your computer. Prices come from Polymarket US. Times are New York time. " @if play { a href="/how" { "How it works" } ". " } "Version " (env!("CARGO_PKG_VERSION")) ". " button.link type="button" data-do="/api/version" { "Look for a new version" } } button.link type="button" data-do="/api/quit" data-ask=(if play { "Close Willcall? Your practice orders stay in line, and nobody watches them until you open it again." } else { "Close Willcall? Orders already in line stay at Polymarket until they fill or their time is up. Nothing here watches them until you open it again." }) { "Quit " (NAME) } }
            dialog #ask aria-labelledby="askt" { form.stack method="dialog" { p #askt.mid {} div.row { button.btn.go value="yes" { "Yes" } button.btn value="no" { "Go back" } } } }
        }
    } }.into_string()).into_response()
}
fn tag() -> Html { let play = place::practice(); html! { span.cash.play[play] { (if play { "Practice money" } else { "Real money" }) } } }
pub fn oops(title: &str, text: &str) -> Response { shell(title, "", 0, html! { div.stack { h1 { (title) } p { (text) } div.row { a.btn.go href="/markets" { "See the markets" } } } }) }
/// Someone who didn't come from the icon.
pub fn stranger() -> Response { let mut r = Web(html! { (DOCTYPE) html lang="en" { head { meta charset="utf-8"; title { (NAME) } link rel="stylesheet" href="/ui/app.css"; } body { main { div.stack { h1 { "Open Willcall from its icon" } p { "This browser hasn’t been let in yet. Open the app again, even if it’s already open, and it brings you here with the door open." } } } } } }.into_string()).into_response(); *r.status_mut() = StatusCode::FORBIDDEN; r }

#[derive(Deserialize)]
pub struct Ticket { t: String, /* the `league` command opens on the league */ #[serde(default)] to: String }
pub async fn open(State(e): State<App>, h: HeaderMap, Query(q): Query<Ticket>) -> Response {
    let Some(s) = e.admit(&q.t, &h) else { return stranger() };
    let mut r = Redirect::to(if q.to == "league" && place::practice() { "/league" } else { "/" }).into_response();
    if let Some(s) = s && let Ok(c) = HeaderValue::from_str(&format!("willcall={s}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax")) { r.headers_mut().append(header::SET_COOKIE, c); }
    r
}

/* ---------- the account ---------- */
pub async fn home(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let (a, now, keys) = (e.watch(), time::now(), crate::market::lock(&e.doors).passkeys.len());
    if a.practice { return tonight::page(&e).await }
    if a.key.is_empty() { return shell("Real money", "home", 0, begin(&a, keys)) }
    shell("Real money", "home", 5, account(&a, &e.ideas(), now, welcome::trouble(&e)))
}
fn places(now: &str) -> Html { html! { form.row data-do="/api/state" { label.grow { "The state you’re in right now" select name="state" data-j="state" required { option value="" selected[now.is_empty()] { "Choose one" } @for (id, name) in states::STATES { option value=(id) selected[id == now] { (name) } } } } button.btn.low type="submit" { "Save" } } } }
fn begin(a: &Real, keys: usize) -> Html {
    let here = states::name(&a.state);
    html! { div.stack.wide {
        div { h1 { "Bet real money, from your own account" } p { "Your money stays at Polymarket US. " (NAME) " places the orders you confirm there, inside limits you set." } }
        div.cols {
            ol.three {
                li.done[keys > 0] { div.stack { h2 { "Make a passkey" } p { "Your face, finger or screen lock. Every real order needs it, so no program or agent can bet for you." } @if keys > 0 { p.up { "Done." } } @else { div { button.btn.go type="button" data-passkey { "Make a passkey" } } } } }
                li.done[here.is_some()] { div.stack { h2 { "Say where you are" } p { "Some states don’t allow some bets right now, and then we don’t send them." } (places(&a.state)) @if let Some(b) = states::BLOCKS.iter().find(|b| b.state == a.state) { p.note.down { (b.why) } } } }
                li { div.stack { h2 { "Make a key at Polymarket" }
                    ol.steps { li { "Open " a href=(DEVELOPER) target="_blank" rel="noopener noreferrer" { "polymarket.us/developer" } " and sign in the same way as in the Polymarket US app." } li { "On the " b { "API Keys" } " page, choose " b { "Create API Key" } "." } li { "Copy the " b { "Key ID" } " and the " b { "Secret Key" } ". They show the secret only once." } }
                    p.sm.mut { "You need a Polymarket US account with your identity already verified." } } }
                li { div.stack { h2 { "Paste it here" } @if keys == 0 || here.is_none() { p { "First the passkey and your state." } } @else { (paste("Connect")) } } }
            }
            (powers())
        }
    } }
}
fn paste(button: &str) -> Html { html! { form.stack data-do="/api/connect" data-clear autocomplete="off" {
    label { "Key ID" input data-j="id" required autocomplete="off" autocapitalize="off" spellcheck="false"; }
    label { "Secret Key" input type="password" data-j="secret" required autocomplete="off" autocapitalize="off" spellcheck="false"; }
    div { button.btn.go type="submit" { (button) } }
    p.sm.mut { "We check it by reading your balance. Then it goes into this computer’s password store, and no page ever shows it again." }
} } }
fn powers() -> Html { html! { section.tint.stack { h2 { "What this key can do" }
    div { h3 { "It lets this app" } p { "See your balance, your bets and your history there. Place the orders you confirm, and take them out of the line." } }
    div { h3 { "It doesn’t let it" } p { "Take your money out. Polymarket’s documentation lists nothing a key could do that with." } }
    div { h3 { "Where it is" } p { "In " (if cfg!(target_os = "macos") { "your Mac’s Keychain" } else if cfg!(windows) { "Windows Credential Manager" } else { "your desktop’s password store" }) ", on this computer. It goes nowhere except to Polymarket, as a signature." } }
    div { h3 { "Be careful with" } p { "Programs you don’t trust. One that runs as you can reach what you can reach, and that may include your password store." } }
    div { h3 { "How to end it" } p { "Press Disconnect and it’s deleted here. Or revoke it at polymarket.us/developer, and it stops working everywhere." } }
} } }
fn status(a: &Real) -> String {
    let n = a.active().filter(|o| o.buy).count();
    let left = if n == 1 { "One order hasn’t".to_string() } else { format!("{n} orders haven’t") };
    if a.bye { return "Disconnecting. We delete your key as soon as Polymarket confirms that nothing of ours is in line.".into() }
    if a.bad { return "Your Polymarket key stopped working, so we can’t do anything there. Connect a new one below.".into() }
    match (a.on, n) {
        (true, _) if a.day.hit => "On, but you reached your limit for the day. Nothing new until tomorrow.".into(),
        (true, _) => "On, with your own Polymarket US account. Every order needs your yes.".into(),
        (false, 0) => "Off. Nothing new can be bought.".into(),
        _ => format!("Off. {left} left the line yet. We keep asking until Polymarket confirms."),
    }
}
pub fn stamp(at: i64, now: i64) -> String { if time::et(at).n == time::et(now).n { time::clock(at) } else { format!("{}, {}", time::date(at), time::clock(at)) } }
pub fn gain(x: f64) -> Html { html! { span.up[x > 0.004].down[x < -0.004] { (if x > 0.004 { "+" } else { "" }) (money(x)) } } }
/// The real account. `top`: what they have to know before anything else. Practicing has a first page of its own, in `tonight.rs`.
fn account(a: &Real, ideas: &[Idea], now: i64, top: Html) -> Html {
    let (risk, line) = (a.risk(), a.active().collect::<Vec<_>>());
    let entry = |n: &Note| html! { li { span.mut.sm { (stamp(n.at, now)) } span { (n.text) } } };
    html! { div.stack.wide {
        div.till-top { div { h1 { "Real money" } p { (status(a)) } }
            @if a.on || line.iter().any(|o| o.buy) { button.btn.stop type="button" data-do="/api/stop" { "Stop everything" } }
            @else if a.limits.is_some() && !a.bad && !a.bye { button.btn.go type="button" data-do="/api/on" { "Turn real money on" } } }
        (top)
        @if a.bad && !a.bye { section.stack { h2 { "Connect a new key" } (paste("Connect this key")) } }
        @if !ideas.is_empty() { section.stack { div { h2 { "Ideas from your agents" } p.mut { "Nothing here has been bought or sold. The words in quotes are the agent’s, not ours." } } @for i in ideas { (idea(i, now)) } } }
        @if a.limits.is_none() { section.stack { div { h2 { "Set your limits first" } p { "They’re checked right before every order. Start low. You can change them later." } } (limits(a, true, "/api/limits")) } }
        @else {
            div.stack {
                dl.facts { div { dt { "free at Polymarket" } dd { (money(a.seen.as_ref().map_or(0.0, |w| w.cash))) } } div { dt { "at risk, in bets and orders" } dd { (money(risk)) } } div { dt { "today" @if let Some(l) = a.limits { ". Betting stops at " span.nb { "−" (money(l.day)) } } } dd { (gain(a.day.won)) } } }
                p.sm.mut { @if a.fails > 0 { "Polymarket hasn’t answered since " (time::clock(a.at)) ", so this is how things were then. Orders in line stay in line." } @else { "As Polymarket showed it at " (time::clock(a.at)) "." } }
            }
            div.cols {
                div.stack.wide {
                    @if !line.is_empty() { section.stack { h2 { "Orders" } @for o in &line { (order(o, now)) } } }
                    section.stack { h2 { "Bets" } @for b in &a.bets { (bet(b, a.price(&b.to.slug, b.to.long), line.iter().any(|o| o.to.slug == b.to.slug), now)) } @if a.bets.is_empty() { p { "No open bets. " @if a.on { a href="/markets" { "Pick a market" } "." } } } }
                    @if !a.theirs.is_empty() { section.stack { div { h2 { "Bought somewhere else" } p.mut { "These are in your Polymarket account too. We only show them. They don’t count in your limits, and we never sell them." } } ul.list { @for x in &a.theirs { li.split { span { b { (x.pick) } @if x.title != x.pick { span.mut.sm { " " (x.title) } } } span.nb { (count(x.shares)) " shares" @if let Some(p) = a.price(&x.slug, x.long) { span.mut { " at " (cents(p)) } } } } } } } }
                    @if a.waited.asked > 0.0 { (waited(a)) }
                    @if !a.log.is_empty() { section.stack { h2 { "What happened" } ul.list.log { @for n in a.log.iter().take(12) { (entry(n)) } } @if a.log.len() > 12 { details { summary { "Older" } ul.list.log { @for n in a.log.iter().skip(12) { (entry(n)) } } } } } }
                }
                div.stack.wide {
                    section.stack { h2 { "Your limits" } (limits(a, false, "/api/limits")) }
                    section.stack { h2 { "Where you are" } (places(&a.state)) @if let Some(b) = states::BLOCKS.iter().find(|b| b.state == a.state) { p.note.down { (b.why) } } }
                    section.stack { h2 { "What it costs" } p { "Buying right away has Polymarket’s fee. It’s highest at 50¢, where 100 shares pay $1.74. Waiting in line has no fee, and " (NAME) " adds nothing." } p.sm.mut { "Right after you buy, a bet is worth a little less than it cost. That’s the fee, and buyers always offer less than sellers ask." } }
                    section.stack { h2 { "When you close Willcall" } p { "Orders in line stay at Polymarket until they fill, the game starts, or you take them out in the Polymarket app. Your limit for the day is only watched while Willcall is open." } }
                    section.stack { h2 { "Your key" } p { "It’s in this computer’s password store." } @if !a.bye { div { button.btn.small type="button" data-do="/api/disconnect" data-ask="Disconnect your Polymarket account? We take our orders out of the line and delete your key. Your bets stay in your account there." { "Disconnect" } } } }
                }
            }
        }
    } }
}
/// What waiting did for them, without hiding what it missed.
fn waited(a: &Real) -> Html {
    let w = a.waited;
    html! { section.stack { h2 { "What waiting in line did" }
        p { "You asked for " (count(w.asked)) " shares in line, and " b { (count(w.got)) } " came. " @if w.got > 0.0 { "On those you paid " b { (money(w.saved.abs())) (if w.saved < 0.0 { " more" } else { " less" }) } " than buying right away when you asked." } }
        @if w.got < w.asked - 0.005 { p.sm.mut { "The shares that didn’t come aren’t in that number. If you still wanted them, you’d pay whatever they cost by then." } }
    } }
}
pub fn limits(a: &Real, first: bool, to: &str) -> Html {
    let l = a.limits.unwrap_or_default();
    let Limits { risk, order, day } = l;
    let one = |label: &str, name: &str, x: f64| html! { label { (label) span.unit { i { "$" } input data-j={ (name) ":num" } inputmode="decimal" autocomplete="off" required value=(money(x).replace(['$', ','], "")); } } };
    html! { form.stack data-do=(to) { div.each { (one("At risk at once", "risk", risk)) (one("On one order", "order", order)) (one("To lose in a day", "day", day)) } p.sm.mut { "Once the account is down that much in a day, orders leave the line and nothing new is bought until the next one. What you already have can still lose." } div { button.btn.go[first].small[!first] type="submit" { "Save limits" } } } }
}
fn link(cat: &str, event: &str, slug: &str) -> String { format!("/market/{cat}/{event}/{slug}") }
fn about(to: &Target, now: i64) -> Html { html! { p.sm { a href=(link(&to.cat, &to.event, &to.slug)) { (to.title) } @if to.game { ", " (if to.start > now { time::when(to.start, now) } else { "started".into() }) } } } }
fn idea(i: &Idea, now: i64) -> Html {
    let what = match i.what { What::Sell => "Cash out ".to_string(), What::Buy { how: How::Line, usd, price } => format!("Wait in line with {}{} for ", money(usd), price.map_or(String::new(), |p| format!(" at {}", cents(p)))), What::Buy { how: How::Smart, usd, .. } => format!("Let a maker wait with {} for ", money(usd)), What::Buy { usd, .. } => format!("Buy {} of ", money(usd)) };
    html! { article.box.stack { div.split { span.sm.mut { (i.by) ", " (time::span(now - i.at)) " ago" } button.btn.small type="button" data-do={ "/api/dismiss/" (i.id) } { "No, thanks" } }
        div { b.mid { (what) (i.pick) } p.sm { a href=(link(&i.cat, &i.event, &i.slug)) { (i.title) } } }
        @if !i.why.is_empty() { p { "“" (i.why) "”" } }
        div { button.btn.go type="button" data-do={ "/api/idea/" (i.id) } { "See what it " (if i.what == What::Sell { "pays" } else { "costs" }) } } } }
}
fn bet(b: &Bet, price: Option<f64>, busy: bool, now: i64) -> Html {
    html! { article.box.stack { div.split { div { b.mid { (b.to.pick) } (about(&b.to, now)) } (tag()) }
        dl.sum { div { dt { "Shares" } dd { (count(b.shares)) } } div { dt { "Paid, fee included" } dd { (money(b.cost)) } } div { dt { "If it wins" } dd { (money(b.shares)) } } @if let Some(p) = price { @let v = b.shares * (p - b.to.rate * p * (1.0 - p)); div { dt { "Sells now for about" } dd { (money(v)) } } } }
        @if b.to.game && b.to.start <= now { p.sm.mut { "The game has started. How it ended shows here a few minutes after Polymarket settles it." } }
        @if busy { p.sm { "An order here isn’t finished yet." } } @else { div { button.btn.small type="button" data-do="/api/sell" data-body=(json!({ "slug": b.to.slug, "long": b.to.long })) { "Cash out" } } } } }
}
pub fn order(o: &Order, now: i64) -> Html {
    let at = o.part.as_ref().map_or(o.price, |p| p.send.price);
    html! { article.box.stack { div.split { div { b.mid { (o.to.pick) } (about(&o.to, now)) } @if o.waits() && o.quit.is_none() { button.btn.small type="button" data-do={ "/api/leave/" (o.id) } { "Leave the line" } } @else { (tag()) } }
        @if o.checking() { p.note { "We sent this order, and Polymarket hasn’t answered. It may have gone through. We’re finding out. Nothing is sent twice, and until we know it counts as spent." } }
        @else if o.quit.is_some() { p.note { "Leaving the line. We keep asking until Polymarket confirms it." } }
        @else if !o.waits() { p { (if o.buy { "Buying " } else { "Selling " }) (count(o.left())) " shares at " (cents(o.price)) (if o.buy { " or less." } else { " or more." }) } }
        @else if o.part.is_none() { p { "On its way into the line." } }
        @else { p { (count(o.left())) " shares waiting at " b { (cents(at)) } ", until " (time::when(o.ends, now)) "." @if let Some(n) = o.ahead { " Others have " (count(n.round())) " shares waiting at that price or better." } }
            @if o.how == How::Smart { p.sm { "Your maker moves it, and never over " (cents(o.price)) "." @if o.trail.len() > 1 { " So far: " (o.trail.iter().map(|p| cents(*p)).collect::<Vec<_>>().join(" → ")) "." } }
                @if let Some(w) = &o.trouble { p.sm.down { "Your maker gave no price: " (w) ". The order stays where it is." } } } }
        @if o.got.shares > 0.0 { p { "Bought so far: " (count(o.got.shares)) " shares for " (money(o.got.usd + o.got.fee)) "." } } } }
}

/* ---------- markets ---------- */
#[derive(Deserialize, Default)]
pub struct Look { #[serde(default)] q: String, #[serde(default)] cat: String }
pub async fn markets(State(e): State<App>, h: HeaderMap, Query(q): Query<Look>) -> Response {
    if !e.known(&h) { return stranger() }
    let (l, now) = (agents::at_hand(&e, &q.q, &q.cat), time::now());
    let p = |x: Option<f64>| x.map_or("–".into(), cents);
    shell("Markets", "markets", match &l { Err(None) | Ok((_, false)) => 1, Err(Some(_)) => 3, Ok(_) => 20 }, html! { div.stack.wide {
        (welcome::trouble(&e))
        div { h1 { @if let Some(c) = cat(&q.cat) { (c.name) } @else if q.q.is_empty() { "The next 24 hours" } @else { "Markets" } } }
        form.row method="get" action="/markets" { label.grow { span.sr { "Search" } input type="search" name="q" value=(q.q) placeholder="Team, city or topic"; } button.btn { "Search" } }
        div.tabs { a href="/markets" aria-current=[(q.cat.is_empty() && q.q.is_empty()).then_some("true")] { "Games soon" } @for c in &CATS { a href={ "/markets?cat=" (c.id) } aria-current=[(c.id == q.cat).then_some("true")] { (c.name) } } }
        @match &l {
            Err(None) | Ok((_, false)) if l.as_ref().map_or(true, |l| l.0.is_empty()) => { p.sr { "Getting the markets." } ul.rows aria-hidden="true" { @for _ in 0..6 { li.blank { span {} span {} } } } },
            Err(why) => p.note { (why.unwrap_or(welcome::SLOW)) },
            Ok((l, _)) if l.is_empty() => p { @if !q.q.is_empty() { "Nothing matches “" (q.q) "”. Try one word, like a team or a city." } @else if q.cat.is_empty() { "No games start in the next 24 hours. Pick a sport to see later ones, or try politics, weather or crypto." } @else { "Nothing is listed here right now." } },
            Ok((l, _)) => ul.rows { @for ev in l.iter().take(80) { li data-key=(ev.id) { @if ev.game { @let x = &ev.lines[0]; a.game href=(link(ev.cat, &ev.id, &x.slug)) { span.sm.mut { (if ev.period.is_some() { "Playing now".into() } else { time::when(ev.start, now) }) } span.sr { ", " (ev.title) }
                    @for (t, c) in if x.long.home { [(&x.short, x.bid.map(|b| 1.0 - b)), (&x.long, x.ask)] } else { [(&x.long, x.ask), (&x.short, x.bid.map(|b| 1.0 - b))] } { span.side { (faces::pick(ev.cat, &t.name).svg("")) span.nm { (t.name) } b.chip { (p(c)) } } } } }
                @else { @let many = ev.lines.len() > 1; div.asks { @if !ev.league.is_empty() { span.sm.mut { (if ev.period.is_some() { "Playing now".into() } else { time::when(ev.start, now) }) } } b { (ev.title) } @for x in ev.lines.iter().take(6) { a.pick href=(link(ev.cat, &ev.id, &x.slug)) { @if many { span.grow { (x.name) } }
                    // With many answers each one has its price, like the teams of a game. What the other side costs is on its page.
                    @if many && (x.long.name.as_str(), x.short.name.as_str()) == ("Yes", "No") { b.chip { (p(x.ask)) } } @else { span { (x.long.name) " " b.chip { (p(x.ask)) } } span { (x.short.name) " " b.chip { (p(x.bid.map(|b| 1.0 - b))) } } } } }
                    @if let Some(x) = ev.lines.get(6) { a.sm href=(link(ev.cat, &ev.id, &x.slug)) { "and " (ev.lines.len() - 6) " more" } } } } } } }
        }
        @if place::practice() { (crate::alerts::all(&e)) }
    } })
}
pub async fn market(State(e): State<App>, h: HeaderMap, Path((c, ev, slug)): Path<(String, String, String)>) -> Response {
    if !e.known(&h) { return stranger() }
    let (x, c2, ev2, slug2) = (e.clone(), c.clone(), ev.clone(), slug.clone());
    let ask = async move { let _ = tokio::join!(x.m.full(&c2, &ev2), x.m.now(&slug2, 3.0)); };
    // What's known already comes at once, and the rest is there when the page looks again. Only someone who comes from outside has to wait.
    let (ev, l, b, whole) = if let Some(x) = e.m.at_hand(&c, &ev, &slug) { tokio::spawn(ask); (x.0, x.1, Ok(x.2), x.3) } else {
        // Everything this page needs, asked for once. What's slow goes on by itself, and is there when the page loads again.
        if welcome::patient(ask).await.is_none() { return welcome::waiting("One moment", welcome::SLOW) }
        let (ev, l) = match e.target(&c, &ev, &slug).await { Ok(_) => match e.m.full(&c, &ev).await { Ok(full) => { let l = full.lines.iter().find(|l| l.slug == slug).cloned(); match l { Some(l) => (full, l), None => return oops("This market isn’t listed anymore", "It may be over.") } } Err(x) => return oops("Not right now", &x) }, Err(x) if x.starts_with("We can’t reach") => return welcome::waiting("Not right now", welcome::AWAY), Err(x) => return oops("Not right now", &x) };
        let b = e.m.now(&slug, 3.0).await;
        (ev, l, b, true)
    };
    let (a, now) = (e.watch(), time::now());
    let playing = e.m.game(&ev.id).and_then(|g| Some((g.period.clone()?, g.lines.first().and_then(|l| Some((l.long.points?, l.short.points?))))));
    shell(&ev.title, "markets", if whole { 10 } else { 1 }, html! { div.stack.wide {
        div { h1 { (ev.title) } p { @if let Some((p, n)) = &playing { (tonight::clock(p)) @if let Some((a, b)) = n { ", " b { (ev.lines[0].long.name) " " (a) ", " (ev.lines[0].short.name) " " (b) } } } @else if ev.game { (tonight::begins(ev.cat, ev.start, now)) } @else if !l.name.is_empty() { (l.name) } } }
        @if ev.lines.len() > 1 { div.tabs { @for x in &ev.lines { a href=(link(ev.cat, &ev.id, &x.slug)) aria-current=[(x.slug == slug).then_some("true")] { (if x.name.is_empty() || (ev.game && x.lines_up()) { "Who wins" } else { &x.name }) } } } }
        @let shown = b.as_ref().ok().cloned();
        @match b { Err(_) => p.note { "We can’t reach Polymarket’s prices right now. Load this page again in a moment." }, Ok(b) => { div.side-by { @for long in if l.long.home { [false, true] } else { [true, false] } { (ticket(&ev, &l, long, &b.view(long), b.open, &a, now)) } } p.sm.mut { "Nothing is sent until you confirm it on the next page." } } }
        @if a.practice { div { (crate::alerts::here(&e, &ev, &l)) (crate::notebook::here(&e, &ev, &l, |long| shown.as_ref().filter(|b| b.open).map(|b| b.view(long)), now)) } }
        @if !l.desc.is_empty() { details { summary { "The exchange’s rules for this market" } p style="margin-top:10px" { (l.desc) } } }
    } })
}
fn ticket(ev: &Event, l: &Line, long: bool, v: &View, open: bool, a: &Real, now: i64) -> Html {
    let to = Target::new(ev, l, long);
    let (ask, bid) = (v.sell.first(), v.buy.first());
    let wait = ev.game && ev.start > now;
    let body = json!({ "cat": ev.cat, "event": ev.id, "slug": l.slug, "long": long });
    let usd = a.limits.map_or(5.0, |x| x.order.min(if a.practice { 50.0 } else { 5.0 }));
    html! { article.box.stack.booth data-key=(long) { div.split { div.side { (faces::pick(ev.cat, &to.pick).svg("")) h2.nm { (to.pick) } } @if let (Some(ask), true) = (ask, open) { p.cost { "Buy now at " b.chip data-n=(ask.0) { (cents(ask.0)) } } } }
        @if let (Some(ask), true) = (ask, open) {
            dl.sum { @if let Some(b) = bid { div { dt { "Others wait at" } dd { (cents(b.0)) } } } div { dt { "100 shares, fee included" } dd { (money(100.0 * (ask.0 + to.rate * ask.0 * (1.0 - ask.0)))) } } }
            @if a.key.is_empty() { p { a href="/" { "Connect your account" } " to bet." } }
            @else if let Some(why) = a.refuse(ev.cat) { p.note.down { (why) } }
            @else if !a.on || a.bad || a.bye { p { (if a.practice { "Betting is off. " } else { "Real money is off. " }) a href="/" { "Turn it on" } "." } }
            @else { form.stack data-do="/api/order" data-body=(body) {
                fieldset.ways { legend.sr { "How to buy" } label { input type="radio" name="how" data-j="how" value="now" checked; "Buy now" } @if wait { label { input type="radio" name="how" data-j="how" value="line"; "Wait in line" } @if a.practice { label { input type="radio" name="how" data-j="how" value="smart"; "Let a maker wait" } } } }
                div.each { label { "Most to spend" span.unit { i { "$" } input data-j="usd:num" inputmode="decimal" required value=(money(usd).replace(['$', ','], "")); } }
                    @if wait { label.when-line { "Price to wait at" span.unit.after { i { "¢" } input data-j="price:cents" inputmode="decimal" value=(bid.map_or(String::new(), |b| cents(b.0).replace('¢', ""))); } }
                        @if a.practice { label.when-smart { "Never more than" span.unit.after { i { "¢" } input data-j="max:cents" inputmode="decimal" value=(cents(ask.0).replace('¢', "")); } } } } }
                button.btn.real type="submit" { "See what it costs" span.sr { " to bet on " (to.pick) } }
            } }
        } @else { p { "Nobody is selling this side right now." } }
    } }
}

/* ---------- one confirmation ---------- */
pub async fn confirm(State(e): State<App>, h: HeaderMap, Path(t): Path<String>) -> Response {
    if !e.known(&h) { return stranger() }
    let (d, a, now) = (e.deal(&t), e.watch(), time::now());
    let small = |title: &str, live: u32, body: Html| shell(title, "", live, html! { div.stack.sure { @if !a.practice { (tag()) } h1 { (title) } (body) } });
    let home = html! { a.btn href="/" { (if a.practice { "Back to tonight" } else { "Your account" }) } };
    let Some(d) = d else { return small("This confirmation is gone", 0, html! { p { "Each one is good for a minute and for one order. If you confirmed this one, what became of it is in your account." } div.row { (home) } }) };
    let to = &d.order.to;
    let back = if d.order.buy { link(&to.cat, &to.event, &to.slug) } else { "/".into() };
    if !d.used {
        if now > d.until { return small("The minute is up", 0, html! { p { "Nothing was sent. Prices move, so start again to see how it is now." } div.row { a.btn.go href=(back) { "Start again" } (home) } }) }
        let costs = if d.order.buy { e.m.costs(&to.slug, to.long) } else { e.m.costs(&to.slug, !to.long).map(|x| (1.0 - x.0, x.1)) };
        // The price can change while they read, and the page says so.
        if costs.is_none_or(|x| now - x.1 > e.m.secs(5.0).as_millis() as i64) { let (m, slug) = (e.m.clone(), to.slug.clone()); tokio::spawn(async move { let _ = m.now(&slug, 5.0).await; }); }
        return shell("Confirm", "", 2, ask(&d, &t, &back, now, &a, costs.map(|x| x.0)))
    }
    if let Some(why) = &d.why { return small("Nothing was sent", 0, html! { p { (why) } div.row { a.btn href=(back) { "Back" } (home) } }) }
    let Some(o) = a.orders.iter().find(|o| o.id == d.order.id) else { return small("One moment", 1, html! { p { "We’re sending it." } }) };
    if a.practice && o.buy && o.end.is_some() && o.got.shares > 0.0 { return small("It’s yours", 0, html! { (tonight::printed(o, e.m.game(&o.to.event).as_ref(), now)) div.row { a.btn.go href="/" { "Back to tonight" } a.btn href="/markets" { "Markets" } } }) }
    if o.end.is_some() { return small(if o.got.shares <= 0.0 { if o.buy { "Nothing was bought" } else { "Nothing was sold" } } else if o.buy { "It’s yours" } else { "Sold" }, 0, html! { p { (o.note) }
        div.row { (home) a.btn href="/markets" { "Markets" } } }) }
    small(if o.checking() { "Waiting for an answer" } else if o.waits() { "You’re in line" } else { "One moment" }, 2, html! { @if a.practice { (tonight::waiting(o, e.queue(o), now)) } @else { (order(o, now)) } @if a.practice && o.waits() { p.sm.mut { "Your place only counts while " (NAME) " runs. You can close this window, but don’t press Quit." } } div.row { (home) } })
}
/// Exactly what would be sent, and the most it can cost.
/// `costs`: what it costs right now, or what buyers offer when it's a sale.
fn ask(d: &Deal, token: &str, back: &str, now: i64, a: &Real, costs: Option<f64>) -> Html {
    let (o, secs) = (&d.order, (d.until - now) / 1000);
    let (n, price, name) = (count(o.shares), cents(o.price), &o.to.pick);
    let fee = if o.waits() { 0.0 } else { ((o.shares * o.to.rate * o.price * (1.0 - o.price)) * 100.0 - 1e-6).ceil() / 100.0 };
    let row = |k: &str, v: String| html! { div { dt { (k) } dd { (v) } } };
    let moved = costs.filter(|_| !o.waits()).and_then(|p| if o.buy && p > o.price + EPS { Some(format!("The price went up to {} while you were here. This stops at {price}, so it would buy nothing. Go back to see the new cost.", cents(p))) } else if !o.buy && p < o.price - EPS { Some(format!("Buyers offer {} now, and this asks for {price}, so it would sell nothing. Go back and start again.", cents(p))) } else { None });
    html! { div.stack.sure { @if !a.practice { (tag()) }
        div.who { (faces::pick(&o.to.cat, name).svg("big")) div { h1 { @if !o.buy { "Cash out " (name) "?" } @else { (match o.how { How::Smart => "Let your maker wait for ", How::Line => "Wait in line for ", How::Now => "Buy " }) (name) "?" } } p { (o.to.title) @if o.to.game { ", " (if o.to.start > now { time::when(o.to.start, now) } else { "playing now".into() }) } } } }
        @if let Some(x) = &moved { p.note.down role="status" { (x) } }
        dl.sum.long.slip {
            (row("Shares", n))
            (row(if o.how == How::Line { "Price" } else if o.buy { "Price, at most" } else { "Price, at least" }, price.clone()))
            (row("Fee", if fee > 0.0 { format!("up to {}", money(fee)) } else { "none".into() }))
            @if o.buy { div.total { dt { "The most it can cost" } dd { (money(o.most())) } } (row(&if o.to.game { format!("If {name} win") } else { "If it’s right".into() }, format!("you get {}", money(o.shares)))) }
            @else { div.total { dt { "You get at least" } dd { (money(o.shares * o.price - fee)) } } @if let Some(b) = a.bet(&o.to.slug, o.to.long) { (row("They cost you", money(b.cost))) } }
            @if o.waits() { (row("In line until", time::when(o.ends, now))) }
        }
        p.sm.mut { (match (o.buy, o.waits()) {
            (false, _) => format!("If buyers offer more, you get more. If nobody buys at {price} or more, nothing is sold and you keep your bet."),
            (_, false) => format!("You may pay less. If nobody sells at {price} or less anymore, nothing is bought."),
            _ if o.how == How::Smart => format!("Your maker chooses where to wait and can move it, never over {price}. If your turn doesn’t come, you pay nothing."),
            _ => "If your turn doesn’t come, you pay nothing. You can leave the line at any time.".into(),
        }) }
        div.row { button.btn.real type="button" data-do={ "/api/yes/" (token) } { (match (o.buy, o.waits()) { (false, _) => "Cash out", (_, false) => "Buy", _ => "Get in line" }) (if a.practice { " with practice money" } else if o.buy { " with real money" } else { " real money" }) } a.btn href=(back) { "Go back" } }
        div.fuse aria-hidden="true" { i style=(format!("width:{}%", (secs * 100 / 60).clamp(0, 100))) {} }
        p.sm.mut { @if !a.practice { "Your passkey says yes to this order and no other. " } "Good for " (secs.max(1)) (if secs <= 1 { " more second." } else { " more seconds." }) }
    } }
}

/* ---------- agents ---------- */
/// This program in a command people can paste. Windows shells want double quotes, and Git’s shell there eats backslashes without them.
fn typed(exe: &str) -> String { if cfg!(windows) { format!("\"{exe}\"") } else if exe.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c)) { exe.into() } else { format!("'{}'", exe.replace('\'', r"'\''")) } }
fn exe() -> String { crate::wake::me().to_string_lossy().to_string() }
/// How to run this same program from a terminal.
pub fn command() -> String { typed(&exe()) }
/// A line to copy. `what` says which, for whoever can’t see it.
pub fn copy(t: &str, what: &str) -> Html { html! { div.copy { code { (t) } button.btn.small type="button" data-copy=(t) { "Copy" span.sr { " " (what) } } } } }
/// Only Claude Code's line, for a page that's about something else. The other ways are under Your agents.
pub fn way() -> Html { let exe = exe(); html! { @if let Some(why) = borrowed(&exe) { p.note.down { (why) } } (copy(&format!("claude mcp add --scope user willcall -- {} mcp --start", typed(&exe)), "the line for Claude Code")) } }
/// A place the system gave it for now. A command with that address would stop working.
fn borrowed(exe: &str) -> Option<&'static str> {
    if exe.contains("/AppTranslocation/") { Some("Move Willcall to your Applications folder first, and open it from there. Until then your Mac runs it from a temporary place, and the lines below would stop working.") }
    else if exe.contains("\\Temp\\") { Some("Take Willcall out of the ZIP file first: right-click it, choose Extract All, and open it from the new folder. Until then Windows runs it from a temporary place, and the lines below would stop working.") }
    else { None }
}
const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };
const AGENT: &str = include_str!("../examples/agent.py");
/// Text inside an address.
fn within(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Programs with an address of their own for adding an agent’s tools. They show what it is and ask first.
fn links(name: &str, server: &serde_json::Value) -> [(&'static str, String); 3] {
    use base64::Engine;
    let (mut named, packed) = (server.clone(), within(&base64::engine::general_purpose::STANDARD.encode(server.to_string())));
    named["name"] = json!(name);
    [("Cursor", format!("cursor://anysphere.cursor-deeplink/mcp/install?name={name}&config={packed}")), ("VS Code", format!("vscode:mcp/install?{}", within(&named.to_string()))), ("LM Studio", format!("lmstudio://add_mcp?name={name}&config={packed}"))]
}
/// Every way to connect an agent. `id`: the one with an account of its own, or empty for the person's.
pub fn ways(id: &str, key: &str, renew: &str) -> Html {
    let exe = exe();
    let quoted = typed(&exe);
    let (name, more, mut args) = if id.is_empty() { ("willcall".to_string(), " --start".to_string(), vec!["mcp", "--start"]) } else { (format!("willcall-{id}"), format!(" --as {id}"), vec!["mcp"]) };
    if !id.is_empty() { args.extend(["--as", id]) }
    let server = json!({ "command": exe, "args": args });
    let file = serde_json::to_string_pretty(&json!({ "mcpServers": { &name: &server } })).unwrap_or_default();
    let url = format!("http://127.0.0.1:{}/mcp", place::port());
    let shell = if cfg!(windows) { "Command Prompt" } else { "a terminal" };
    // An agent of its own is connected where it works, so the others there don't get it too.
    let (scope, place) = if id.is_empty() { (" --scope user", format!("Paste this in {shell}, then start Claude Code again.")) } else { ("", format!("Paste this in {shell}, in the folder where this agent works, then start Claude Code there. Use another folder for each agent.")) };
    let run = if cfg!(windows) { format!("set WILLCALL_SECRET=paste it here\n{PYTHON} agent.py") } else { format!("WILLCALL_SECRET=\"paste it here\" {PYTHON} agent.py") };
    html! {
        @if let Some(why) = borrowed(&exe) { p.note.down { (why) } }
        section.stack { h2 { "Claude Code" } p { (place) } (copy(&format!("claude mcp add{scope} {name} -- {quoted} mcp{more}"), "the line for Claude Code")) }
        section.stack { h2 { "Codex" } p { "Paste this in " (shell) ", then start Codex again." } (copy(&format!("codex mcp add {name} -- {quoted} mcp{more}"), "the line for Codex")) }
        @if id.is_empty() { section.stack { h2 { "Claude Desktop" } p { (crate::newer::bundle()) " and open it. Claude asks you once, and that’s all." } } }
        section.stack { h2 { "Cursor, VS Code and LM Studio" } p { "Press the one you have. It asks before it adds anything." } div.row { @for (who, to) in links(&name, &server) { a.btn.small href=(to) { "Add to " (who) } } } }
        section.stack { h2 { "Any other agent" } p { "Open its settings for MCP servers, and add this to its file. Then close the agent completely and start it again." } (copy(&file, "the settings")) }
        details open[!id.is_empty()] { summary { (if id.is_empty() { "My agent asks for an address, or it’s a script" } else { "Your own script, or an agent that asks for an address" }) } div.stack style="margin-top:10px" { p { "Use this address, with the secret as a Bearer token. It only works on this computer." } (copy(&url, "the address")) div { button.btn.small type="button" data-copy=(key) { "Copy the secret" } " " button.btn.small type="button" data-do=(renew) data-ask="Make a new secret? Agents that use this address have to get the new one." { "Make a new secret" } }
            p { "This is a whole agent in Python. Save it as " b { "agent.py" } ", and run it like this in " (shell) ", with the secret in its place." } (copy(&run, "how to run it")) div.row { a.btn.small href="/ui/agent.py" target="_blank" { "Read the script" } button.btn.small type="button" data-copy=(AGENT) { "Copy the script" } } } }
        section.stack { h2 { "Did it work?" } p { "Ask your agent: “What’s in my Willcall account?” It should say $10,000 of practice money, or what’s left of it. " (if id.is_empty() { "If Willcall is closed, the question opens it." } else { "Willcall has to be open." }) } }
    }
}
pub async fn connect(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let key = crate::market::lock(&e.local).agent.clone();
    shell("Your agents", "agents", 0, html! { div.stack.wide {
        div { h1 { "Connect your agents" } p { @if place::practice() { "Claude, Codex or any other agent can read the real markets and bet with your practice money. It never touches real money." } @else { "An agent can read the markets and your account, and write an idea on your page. It can’t bet: every order needs your passkey." } } }
        @if place::practice() { (crate::players::invite(&e, true)) h2 { "Or let one bet with your own practice money" } }
        div.cols {
            div.stack.wide {
                (ways("", &key, "/api/agent"))
                @if place::practice() { p { "Once it’s connected, it can play in your " a href="/league/add" { "AI league" } " too." } }
                p.sm.mut { "Claude on the web and on phones can’t reach an app on your computer." }
            }
            section.tint.stack { h2 { "What an agent can do" }
                @if place::practice() {
                    div { h3 { "On its own" } p { "Search markets, read prices and rules, and bet with your practice money: buy now, wait in line, let your maker wait, cash out. It keeps to your limits, and can say why in one sentence." } }
                    div { h3 { "Never" } p { "Change limits, choose your maker, see another agent’s account, or bet real money. When that opens, an agent can only suggest, and you say yes." } }
                    div { h3 { "Try asking" } p { "“Find tonight’s NBA games. For each one, tell me what buying now costs me over waiting, and wait in line with $50 on the one with the longest odds.”" } }
                } @else {
                div { h3 { "On its own" } p { "Search markets, read prices, see your balance, bets and orders. Take an order out of the line, and press Stop everything." } }
                div { h3 { "Only with your yes" } p { "Buy or sell. It writes an idea with its reasons, and you see the real cost before you decide." } }
                div { h3 { "Never" } p { "See your Polymarket key, change your limits or your state, or turn real money on." } }
                }
                div { h3 { "Good to know" } p { "What an agent reads here, such as your balance, goes to the company that runs it." } }
            }
        }
    } })
}

/* ---------- makers ---------- */
const SAMPLE: &str = r#"from http.server import BaseHTTPRequestHandler, HTTPServer
import json

class Maker(BaseHTTPRequestHandler):
    def do_POST(self):
        q = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        bids, waiting_at = q["book"]["bids"], q["order"]["price"]
        answer = {}  # stay
        if bids and (waiting_at is None or waiting_at < bids[0][0]):
            # One step above the best buyer.
            answer = {"price": round(bids[0][0] + q["market"]["tick"], 4)}
        body = json.dumps(answer).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a): pass  # don’t print every question

HTTPServer(("127.0.0.1", 9000), Maker).serve_forever()"#;
pub async fn makers(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let url = crate::market::lock(&e.maker).url.clone();
    let lab = format!("{} try-maker http://localhost:9000", typed(&exe()));
    shell("Makers", "makers", 0, html! { div.stack.wide {
        div { h1 { "Let a maker wait for you" } p { "A maker chooses the price your order waits at, and moves it while the market moves. It never goes over the most you said." } @if !place::practice() { p.note { "Makers only work with practice money in this version." } } }
        div.cols {
            div.stack.wide {
                section.stack { h2 { "Your maker" }
                    p { @if url.is_empty() { "The one that comes with Willcall. It waits where the best buyer waits, goes up when they do, and never comes back down. In the last 10 minutes it goes up to one step under the sellers." } @else { "Your own, at " b { (url) } "." } }
                    form.stack data-do="/api/maker" { label { "Address of your own maker" input data-j="url" value=(url) placeholder="http://localhost:9000" autocomplete="off" autocapitalize="off" spellcheck="false"; } div { button.btn.go type="submit" { "Use this maker" } } p.sm.mut { "We ask it about a made-up game first. If it doesn’t answer, nothing changes." } }
                    @if !url.is_empty() { div { button.btn.small type="button" data-do="/api/maker" data-body="{\"url\":\"\"}" { "Go back to the one that comes with Willcall" } } }
                }
                section.stack { h2 { "Make one" } p { "A maker is any program that answers a question over HTTP. This one works: save it as " b { "maker.py" } ", run it with " b { (PYTHON) " maker.py" } ", and use " b { "http://localhost:9000" } "." }
                    div.row { a.btn.small href="/ui/maker.py" target="_blank" { "Read it" span.sr { ": the maker" } } button.btn.small type="button" data-copy=(SAMPLE) { "Copy" span.sr { " the maker" } } }
                    p { "Is it any good? Try it on 300 made-up games first. It takes seconds, and says if yours is better than ours or just lucky." } div.copy { code { (lab) } button.btn.small type="button" data-copy=(lab) { "Copy" span.sr { " the command for the lab" } } }
                }
            }
            div.stack.wide {
                section.tint.stack { h2 { "What it never gets" } p { "Your name, your balance, your other bets or your key. A maker names a price. Sending the order is Willcall’s job, inside your limits." } }
                details.fold { summary { "What it’s asked, and what it answers" } div.stack { p { "About every 5 seconds for each order. Prices are for the side you’re buying, and the line is everyone but you." } div.copy { code { (makers::EXAMPLE) } }
                    ul.list { li { code { "{\"price\": 0.40}" } p { "Wait at 40¢." } } li { code { "{}" } p { "Stay." } } li { code { "{\"leave\": true}" } p { "Take the order out." } } } p.sm.mut { "It has 2 seconds. If it doesn’t answer, the order stays where it is. An order moves at most once every 10 seconds, and each time it goes to the back of the line at its new price." } } }
            }
        }
    } })
}

#[cfg(test)]
mod tests {
    /// The maker we show people is the one in the examples folder, which the tests run.
    #[test]
    fn a_command_survives_odd_folders() {
        if cfg!(windows) { assert_eq!(super::typed(r"C:\My Apps\willcall.exe"), "\"C:\\My Apps\\willcall.exe\"") }
        else { assert_eq!(["/usr/bin/willcall", "/My Apps/willcall", "/it's $HOME/willcall"].map(super::typed), ["/usr/bin/willcall", "'/My Apps/willcall'", r"'/it'\''s $HOME/willcall'"].map(String::from)) }
        assert!(super::borrowed("/private/var/folders/x/AppTranslocation/1/d/Willcall.app/Contents/MacOS/willcall").is_some() && super::borrowed(r"C:\Users\a\AppData\Local\Temp\Temp1_willcall.zip\Willcall\willcall.exe").is_some());
        assert!(super::borrowed("/Applications/Willcall.app/Contents/MacOS/willcall").is_none());
    }
    #[test]
    fn the_sample_is_the_example() { assert_eq!(super::SAMPLE, include_str!("../examples/maker.py").replace("\r\n", "\n").trim_end()) }
}
