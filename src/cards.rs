//! A bet as a ticket inside the conversation, and the next games to pick from, for programs that can draw them. It's one page with everything in it: nothing is fetched, and every sentence on it is written here.
//! It asks how the bet is doing while someone looks at it, and sells it after a second press, with the tool their agent already has. It has no way to bet: a press on a team says so in the chat, and their agent does it like always.
//! A program that doesn't draw cards never hears of any of this.
use crate::{agents::{self, tool}, faces::{self, bare}, market::{EPS, Event}, morning, office::App, orders::{Bet, How, Order, Real, Target, cents, count, money}, passkey::{mark, secret}, place::{self, NAME}, results::{Past, Tale}, time, tonight::{TASTE, begins, clock, rivals, soon, stand}};
use axum::{http::{HeaderMap, HeaderValue}, response::Response};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use maud::{DOCTYPE, Html, html};
use serde_json::{Value, json};
use std::sync::LazyLock;

/* ---------- who gets one ---------- */
const UI: &str = "io.modelcontextprotocol/ui";
const KIND: &str = "text/html;profile=mcp-app";
/// What a program does with a card. Bare: its model would read the card's data in place of our words. So it only gets the words, and the card asks for the rest itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Draws { No, Bare, Full }
fn can(able: &Value, name: &str) -> Draws {
    if !place::practice() || !able["extensions"][UI]["mimeTypes"].as_array().is_some_and(|l| l.iter().any(|x| x == KIND)) { return Draws::No }
    if ["claude-code", "local-agent-mode"].iter().any(|x| name.starts_with(x)) { Draws::Bare } else { Draws::Full }
}
const BACK: &str = "mcp-session-id";
impl Draws {
    /// Only a label. It opens nothing, so nobody gains anything by making one up.
    fn label(self) -> Option<&'static str> { match self { Draws::No => None, Draws::Bare => Some("cards-bare"), Draws::Full => Some("cards-full") } }
}
/// What a program said about itself: in this very message, or in its first one, which a header brings back. We remember nothing.
pub fn draws(h: &HeaderMap, v: &Value) -> Draws {
    let (p, first) = (&v["params"], v["method"] == "initialize");
    let (able, who) = if first { (&p["capabilities"], &p["clientInfo"]) } else { (&p["_meta"]["io.modelcontextprotocol/clientCapabilities"], &p["_meta"]["io.modelcontextprotocol/clientInfo"]) };
    if first || able.is_object() { return can(able, who["name"].as_str().unwrap_or("")) }
    let l = h.get(BACK).and_then(|x| x.to_str().ok()).unwrap_or("");
    [Draws::Bare, Draws::Full].into_iter().find(|d| place::practice() && d.label().is_some_and(|x| l.starts_with(x))).unwrap_or(Draws::No)
}
/// The header that brings it back, for `willcall mcp`, which passes on what its program says.
pub fn badge(v: &Value) -> HeaderMap { draws(&HeaderMap::new(), v).label().map(|l| (axum::http::HeaderName::from_static(BACK), HeaderValue::from_static(l))).into_iter().collect() }
/// And for a program that came straight to our address, which brings back whatever it's given.
pub fn remember(d: Draws, v: &Value, mut r: Response) -> Response {
    if v["method"] == "initialize" && let Some(x) = d.label().and_then(|l| HeaderValue::from_str(&format!("{l}-{}", &secret()[..16])).ok()) { r.headers_mut().insert(BACK, x); }
    r
}

/* ---------- what they hear ---------- */
pub fn able(d: Draws) -> Value { if d == Draws::No { json!({ "tools": {} }) } else { json!({ "tools": {}, "resources": {}, "extensions": { (UI): {} } }) } }
/// The ticket's own question. No model sees it in its list.
pub const NOW: &str = "ticket_now";
/// The next games, to press. Only for who draws them: `find_markets` says the same in words.
pub const GAMES: &str = "show_games";
pub fn ours(tool: &str, d: Draws) -> bool { place::practice() && (tool == NOW || (tool == GAMES && d != Draws::No)) }
const TICKETS: [&str; 2] = ["practice_bet", "practice_cash_out"];
/// The tools, and which of them come with a card.
pub fn dressed(l: Vec<&'static Value>, d: Draws) -> Value {
    if d == Draws::No { return json!(l) }
    let mut l: Vec<Value> = l.into_iter().cloned().collect();
    l.push(tool(GAMES, "Show the next games", "Shows the customer the next five games on a card, with a price on each side to press. For when they ask what’s on.", json!({}), &[], None));
    for t in l.iter_mut().filter(|t| t["name"] == GAMES || TICKETS.iter().any(|x| t["name"] == *x)) { t["_meta"] = json!({ "ui": { "resourceUri": *URI }, "ui/resourceUri": *URI }) }
    let text = |x: &str| json!({ "type": "string", "description": x });
    let mut now = tool(NOW, "Look at a ticket", "Only for the ticket in the conversation, to ask how its bet is doing. Use my_account instead.", json!({ "ticket": text("Its number."), "market": text("Or the market it’s in."), "said": text("And the words that came with it.") }), &[], None);
    now["_meta"] = json!({ "ui": { "visibility": ["app"] } });
    l.push(now);
    json!(l)
}
/// Every version of the page has an address of its own, so nobody keeps an old one.
static URI: LazyLock<String> = LazyLock::new(|| format!("{ADDRESS}{}-{}", env!("CARGO_PKG_VERSION"), &mark(&PAGE)[..8]));
const ADDRESS: &str = "ui://card/";
fn about() -> Value { json!({ "ui": { "csp": { "connectDomains": [], "resourceDomains": [] }, "prefersBorder": false, "availableDisplayModes": ["inline"] } }) }
/// What else the protocol asks about cards. None: that's not about cards. Err: nothing of ours is there. A conversation from last week still knows an older address, and gets today's page.
pub fn answer(method: &str, p: &Value, new: bool) -> Option<Result<Value, i64>> {
    if !place::practice() { return None }
    let keep = |mut r: Value| { if new { r["ttlMs"] = json!(3_600_000); r["cacheScope"] = json!("public") } r };
    match method {
        "resources/list" => Some(Ok(keep(json!({ "resources": [{ "uri": *URI, "name": "ticket", "title": "Practice ticket", "description": "A practice bet, drawn as a ticket.", "mimeType": KIND, "_meta": about() }] })))),
        "resources/templates/list" => Some(Ok(keep(json!({ "resourceTemplates": [] })))),
        "resources/read" => Some(match p["uri"].as_str().filter(|u| u.strip_prefix(ADDRESS).is_some_and(|x| (1..60).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)))) {
            Some(u) => Ok(keep(json!({ "contents": [{ "uri": u, "mimeType": KIND, "text": *PAGE, "_meta": about() }] }))),
            None => Err(if new { -32602 } else { -32002 }),
        }),
        _ => None,
    }
}
pub const NOWHERE: &str = "There’s nothing at that address.";
/// The app is closed, or this account isn't in it anymore. The ticket stays as it was, and says why. It's no reason to open anything on their screen.
pub fn shut(gone: bool) -> Value {
    let d = json!({ "card": "closed", "text": if gone { format!("This account isn’t in {NAME} anymore.") } else { format!("{NAME} is closed on this computer.") } });
    json!({ "content": [{ "type": "text", "text": d.to_string() }], "structuredContent": d, "isError": false })
}
/// What the card draws, next to the words the tool gave. `since`: when it was asked, because the order it made can't be older.
pub fn data(e: &App, d: Draws, tool: &str, a: &Value, said: &str, since: i64) -> Option<Value> {
    if tool == NOW { return serde_json::from_str(said).ok() }
    if tool == GAMES { return (d == Draws::Full).then(|| games(e)) }
    let (slug, acc) = (a["market"].as_str().filter(|_| d == Draws::Full && TICKETS.contains(&tool))?.rsplit('/').next()?, e.see());
    let mut t = drawn(e, &acc, acc.orders.iter().find(|o| o.at >= since && o.buy == (tool == TICKETS[0]) && o.to.slug == slug)?);
    // For a model that reads this in place of the words after all.
    t["says"] = json!(said);
    Some(t)
}
/// By its number, or by the market and the words when the program didn't pass the number on.
pub fn now(e: &App, a: &Value) -> String {
    let (acc, text) = (e.watch(), |k: &str| a[k].as_str().unwrap_or("").trim());
    if text("ticket") == "games" { return games(e).to_string() }
    let l = || acc.orders.iter().filter(|o| if text("ticket").is_empty() { text("market").rsplit('/').next() == Some(&o.to.slug) } else { o.id == text("ticket") });
    l().find(|o| !o.note.is_empty() && o.note == text("said")).or_else(|| l().next()).map_or_else(|| json!({ "card": "closed", "text": "This ticket isn’t in the practice account anymore." }), |o| drawn(e, &acc, o)).to_string()
}
fn drawn(e: &App, a: &Real, o: &Order) -> Value { ticket(a, &e.name, o, e.m.game(&o.to.event).as_ref(), e.queue(o), time::now()) }

/* ---------- the ticket ---------- */
/// One order is one ticket, with its own shares and what they cost, even when they bet on the same side twice. `own`: the agent whose account this is, or nothing.
/// `again`: seconds until it's worth asking once more. Zero: never.
fn ticket(a: &Real, own: &str, o: &Order, g: Option<&Event>, line: Option<(f64, f64)>, now: i64) -> Value {
    let (to, got, cost) = (&o.to, o.got.shares > EPS, o.got.usd + o.got.fee);
    let mut t = json!({ "card": "ticket", "at": now, "made": o.at, "ticket": o.id, "market": format!("{}/{}/{}", to.cat, to.event, to.slug), "side": if to.long { "yes" } else { "no" }, "url": address(to), "again": 0,
        "sides": sides(to, None), "label": label(to), "foot": foot(own, format!("As of {}, New York time.", time::when(now, now))) });
    let mut add = |x: Value| for (k, v) in x.as_object().into_iter().flatten() { t[k] = v.clone() };
    let stub = |top: &str, big: f64, low: String| json!({ "top": top, "big": money(big), "low": low });
    match (o.buy, o.end) {
        // Still on its way, in or out.
        (_, None) => {
            let waits = o.part.as_ref().filter(|_| o.waits() && o.quit.is_none() && !o.checking());
            add(json!({ "kind": "line", "again": if waits.is_some() { 60 } else { 5 }, "stub": if o.buy { stub("would pay", o.left(), format!("for up to {}", money(o.most()))) } else { stub("still pays", o.left(), "if it isn’t sold".into()) } }));
            if let Some(p) = waits {
                add(json!({ "when": begins(&to.cat, to.start, now.min(to.start - HOURS)), "text": format!("{} shares waiting at {}, until {}.{}", count(o.left()), cents(p.send.price), time::when(o.ends, now), if got { format!(" Bought so far: {} for {}.", count(o.got.shares), money(cost)) } else { String::new() }),
                    "note": if o.how == How::Smart { format!("Your maker moves it, and never over {}.", cents(o.price)) } else { String::new() }, "leave": own.is_empty(),
                    "line": line.map(|(n, first)| json!({ "at": if first > 0.5 { n / first } else { 0.0 }, "text": if n < 1.0 { "You’re next. The next shares sold at this price are yours.".into() } else { format!("{} shares go before yours.{}", count(n.round()), if first > n + 1.0 { format!(" It was {}.", count(first.round())) } else { String::new() }) } })) }));
            } else if o.quit.is_some() { add(json!({ "when": "Leaving the line", "text": "Nothing more is bought." })) }
            else { add(json!({ "when": if o.buy { "Not bought yet" } else { "Not sold yet" }, "text": format!("The price is slow to come. {} as soon as it does, or {}.", if o.buy { "This bet goes in" } else { "This is sold" }, if o.buy { "it’s dropped" } else { "you keep it" }) })) }
        }
        (true, Some(_)) if !got => add(json!({ "kind": "done", "when": "Not bought", "text": o.note.replace(AGENT, "It was taken out"), "stub": stub("cost", 0.0, "nothing was bought".into()) })),
        (false, Some(_)) => match a.bet(&to.slug, to.long) {
            Some(b) if !got => { add(riding(a, own, b, b.shares, b.cost, g, now)); add(json!({ "when": "Not sold", "live": false, "lead": "", "text": o.note, "odds": null })) }
            _ if !got => add(json!({ "kind": "done", "when": "Not sold", "text": o.note, "stub": stub("sold", 0.0, String::new()) })),
            left => { let all = left.is_none().then(|| past(a, o, o.at)).flatten(); add(json!({ "kind": "done", "when": "Cashed out", "stamp": "Sold", "text": o.note, "url": over(own), "stub": all.map_or_else(|| stub("came back", o.got.usd - o.got.fee, "after the fee".into()), |p| stub("came back", p.tale.back, format!("cost {}", money(p.tale.spent)))) })) }
        },
        (true, Some(end)) => match (past(a, o, end), a.bet(&to.slug, to.long)) {
            (Some(p), _) => add(ended(p, o, own, g, now)),
            (_, Some(b)) => { let n = o.got.shares.min(b.shares); add(riding(a, own, b, n, if n < o.got.shares - EPS { b.cost } else { cost }, g, now)); if to.game && !o.why.is_empty() && !begun(to, g, now) { add(json!({ "why": brief(&o.why) })) } }
            _ => add(json!({ "kind": "done", "when": "Gone", "text": "This bet isn’t in the practice account anymore.", "stub": stub("cost", cost, String::new()) })),
        },
    }
    t
}
const HOURS: i64 = 5_400_000;
/// How a note begins when an order was taken out of the line with an agent's tool. The ticket has the same tool, and then it was the customer.
const AGENT: &str = "An agent of yours took it out";
/// The list knows if a game was moved, or began early. Without it, the hour it had when they bet.
fn begun(to: &Target, g: Option<&Event>, now: i64) -> bool { to.game && (g.map_or(to.start, |g| g.start) <= now || g.is_some_and(|g| g.period.is_some())) }
/// A bet that isn't over, and what it takes. `n` and `cost`: this ticket's part of it.
fn riding(a: &Real, own: &str, b: &Bet, n: f64, cost: f64, g: Option<&Event>, now: i64) -> Value {
    let (to, s, need, each) = (&b.to, stand(&b.to, g, now), stand(&b.to, None, now).need, cost / n.max(EPS));
    let (start, scored, on) = (g.map_or(to.start, |g| g.start), !s.now.is_empty(), begun(to, g, now));
    let (price, often) = (a.price(&to.slug, to.long), format!("about {} for you to break even.", morning::times(each)));
    // Before a game the clock says when. Nothing here counts the minutes down.
    let when = match g.and_then(|g| g.period.as_deref()) { Some(p) => clock(p), None if to.game => begins(&to.cat, start, if on { now } else { now.min(start - HOURS) }), None => "Not decided yet".into() };
    let text = if s.over || (scored && !s.need.is_empty()) { s.need.clone() } else if on { format!("{need} There’s no score to show right now.") } else if !to.game || need.is_empty() { format!("“{}” has to be right {often}", to.pick) } else if need == "They have to win." { format!("They have to win {often}") } else { format!("{need} That has to happen {often}") };
    let sell = price.filter(|_| own.is_empty() && a.on && !s.over && !a.active().any(|x| x.to.slug == to.slug)).map(|p| {
        let back = money(b.shares * (p - to.rate * p * (1.0 - p)));
        if b.shares > n + EPS { json!({ "press": "Cash out all of it", "sure": format!("You have more on this than one ticket. Cashing out sells all {} shares for about {back}. They cost {}.", count(b.shares), money(b.cost)) }) }
        else { json!({ "press": format!("Cash out {back}"), "sure": format!("You’d get about {back} back. It cost {}.", money(b.cost)) }) }
    });
    json!({ "kind": "bet", "when": when, "live": scored && !s.over, "sides": sides(to, g), "lead": if scored && !s.over { format!("{}.", s.now) } else { String::new() }, "good": s.good, "text": text,
        "odds": price.filter(|_| !s.over && (on || !to.game)).map(|p| json!({ "at": p, "need": each, "left": format!("The price says {}", percent(p)), "right": format!("You break even at {}", percent(each)) })),
        "stub": { "top": "pays", "big": money(n), "low": format!("cost {}", money(cost)) }, "sell": sell,
        "foot": foot(own, if a.fails > 0 { format!("We can’t reach Polymarket’s prices. This one is from {}, New York time.", time::when(a.at, now)) } else { format!("Price from {}, New York time.", time::when(a.at, now)) }),
        "again": if s.over { 300 } else if scored { 30 } else if on { 60 } else if to.game { ((start - now) / 1000 + 20).clamp(60, 3600) } else { 3600 } })
}
/// It's over. A win and a loss look the same here but for the word, and luck is called luck in both.
fn ended(p: &Past, o: &Order, own: &str, g: Option<&Event>, now: i64) -> Value {
    let (cost, back) = (o.got.usd + o.got.fee, p.tale.back * (o.got.shares / p.tale.shares.max(EPS)).min(1.0));
    let mine = Past { tale: Tale { shares: o.got.shares, spent: cost, back, ..Tale::default() }, ..p.clone() };
    let (made, stamp) = (back - cost, match p.paid { None => "Sold", Some(x) if x > 0.995 => "Won", Some(x) if x < 0.005 => "Lost", _ => "Called off" });
    let text = if p.paid.is_some() { morning::bets(&[&mine]).unwrap_or_default() } else if made.abs() < 0.005 { "You sold before the end, for what it cost.".into() } else { format!("You sold before the end, for {} {} than it cost.", money(made.abs()), if made < 0.0 { "less" } else { "more" }) };
    json!({ "kind": "done", "when": match p.paid { None => "Cashed out", _ if o.to.game => "Final", _ => "Decided" }, "sides": sides(&o.to, g.filter(|g| p.paid.is_some() && g.over())), "stamp": stamp, "text": text, "url": over(own),
        "stub": { "top": "came back", "big": money(back), "low": format!("cost {}", money(cost)) }, "foot": foot(own, format!("{} {}, New York time.", if p.paid.is_some() { "Ended" } else { "Sold" }, time::when(p.end, now))) })
}
/// The finished bet this order was part of: it began before the order was through, and ended after.
fn past<'a>(a: &'a Real, o: &Order, end: i64) -> Option<&'a Past> { a.history.past.iter().find(|p| p.slug == o.to.slug && p.pick == o.to.pick && p.end >= end && p.at <= o.end.unwrap_or(end)) }
/// Both teams, the visitors first, or the question.
fn sides(to: &Target, g: Option<&Event>) -> Vec<Value> {
    let one = |name: &str, n: Option<u32>| json!({ "name": name, "face": faces::pick(&to.cat, name).json(), "points": n, "ours": name == bare(&to.pick) });
    match g.and_then(|g| g.lines.first()).filter(|_| to.game) {
        Some(l) => { let (a, b) = if l.long.home { (&l.short, &l.long) } else { (&l.long, &l.short) }; vec![one(&a.name, a.points), one(&b.name, b.points)] }
        None => match rivals(&to.title).filter(|_| to.game) { Some((a, b)) => vec![one(a, None), one(b, None)], None => vec![json!({ "name": to.title, "face": faces::pick(&to.cat, &to.pick).json(), "points": null, "ours": false, "asks": true })] },
    }
}
/// What they picked, when the gold line under a team doesn't say it all.
fn label(to: &Target) -> &str { if to.game && rivals(&to.title).is_some_and(|(a, b)| a == to.pick || b == to.pick) { "" } else { &to.pick } }
fn percent(p: f64) -> String { format!("{}%", (p * 100.0).round().clamp(1.0, 99.0)) }
fn foot(own: &str, when: String) -> String { if own.is_empty() { when } else { format!("From {own}’s own practice account. {when}") } }
/// The page of the game. Only when its parts can't be anything but a place in our own app.
fn address(to: &Target) -> String {
    let parts = [&to.cat, &to.event, &to.slug];
    if parts.iter().all(|x| !x.is_empty() && !x.starts_with('.') && x.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))) { format!("{}/market/{}/{}/{}", place::site(), to.cat, to.event, to.slug) } else { place::site() }
}
fn over(own: &str) -> String { format!("{}{}", place::site(), if own.is_empty() { "/results" } else { "/scores" }) }
/// An agent's reason, as long as a ticket has room for.
fn brief(s: &str) -> String { if s.chars().count() > 140 { s.chars().take(139).collect::<String>().trim_end().to_string() + "…" } else { s.into() } }

/* ---------- the next games ---------- */
const FEW: usize = 5;
/// For the model: everything that's on, in the words it knows, and what the customer sees of it.
pub async fn show(e: &App) -> Result<String, String> {
    let all = agents::find(e, &json!({})).await?;
    let on = games(e)["games"].as_array().is_some_and(|l| !l.is_empty());
    Ok(if on { format!("The next games are on a card in front of the customer, and when they press a side it comes back as a message from them. This is everything that’s on.\n{all}") } else { all })
}
/// The same games as on the first page: soonest first, without the ones they're in already.
fn games(e: &App) -> Value {
    let (a, now) = (e.watch(), time::now());
    let l = soon(e, &a.bets.iter().map(|b| b.to.event.as_str()).chain(a.active().map(|o| o.to.event.as_str())).collect::<Vec<_>>(), FEW);
    let why = match &l { Err(None) => "The games are still on their way. Ask again in a moment.", Err(Some(w)) => w, Ok(l) if l.is_empty() => "No games are open for bets right now.", _ => "" };
    json!({ "card": "games", "ticket": "games", "at": now, "made": now, "again": 600, "open": a.on, "text": why, "press": format!("Press a team to put {} of practice money on it.", money(TASTE)),
        "games": l.iter().flatten().filter_map(|ev| evening(ev, |l, long| e.m.costs(l, long).map(|x| x.0), now)).collect::<Vec<_>>(), "foot": format!("{}Prices from {}, New York time, before the fee.", if a.on { "" } else { "Betting is off. " }, time::when(now, now)) })
}
/// One game. What a press says is written here too, so the page never makes a sentence of its own.
fn evening(ev: &Event, price: impl Fn(&str, bool) -> Option<f64>, now: i64) -> Option<Value> {
    let (l, the) = (ev.lines.first()?, if ["nba", "nhl", "nfl", "mlb"].contains(&ev.cat) { "the " } else { "" });
    let side = |long: bool| {
        let (us, them, listed) = if long { (&l.long, &l.short, l.ask) } else { (&l.short, &l.long, l.bid.map(|b| 1.0 - b)) };
        let p = price(&l.slug, long).or(listed)?;
        Some(json!({ "name": us.name, "face": faces::pick(ev.cat, &us.name).json(), "price": cents(p), "pays": format!("pays {}", money((TASTE / (p + l.fee * p * (1.0 - p))).round())), "says": format!("Put {} of practice money on {the}{} to beat {the}{}.", money(TASTE), us.name, them.name) }))
    };
    Some(json!({ "when": ev.period.as_deref().map_or_else(|| begins(ev.cat, ev.start, now.min(ev.start - HOURS)), clock), "live": ev.period.is_some(), "sides": [side(!l.long.home)?, side(l.long.home)?] }))
}

/* ---------- the page ---------- */
/// Its shape is there before the bet is, and the script only fills in the words. The typeface is inside too, because a card may not fetch one.
static PAGE: LazyLock<String> = LazyLock::new(|| html! { (DOCTYPE) html lang="en" data-name=(NAME) data-version=(env!("CARGO_PKG_VERSION")) data-pace=(place::pace()) {
    head { meta charset="utf-8"; meta name="viewport" content="width=device-width, initial-scale=1"; meta name="color-scheme" content="light dark"; title { "Practice ticket" } style { (Html::from_already_escaped_const(include_str!("ui/card.css"))) } }
    body { main.wait data-is="card" aria-busy="true" {
        div.cut data-is="paper" { article.tk aria-label="Practice ticket" {
            div.in {
                p.top { span data-is="when" {} span.label data-is="label" {} b.stamp data-is="stamp" hidden {} }
                div.sides data-is="sides" { @for _ in 0..2 { p.side { i {} i {} } } }
                p.need { b data-is="lead" {} " " span data-is="text" {} }
                div data-is="odds" hidden { div.track aria-hidden="true" { i data-is="at" {} s data-is="need" {} } p.split { span data-is="left" {} span data-is="right" {} } }
                div data-is="line" hidden { div.queue aria-hidden="true" { i data-is="spot" {} } p data-is="ahead" {} }
                p.note data-is="note" hidden {}
                p.why data-is="why" hidden {}
            }
            div.stub { span data-is="top" {} b.big data-is="big" {} span data-is="low" {} span.play { "Practice money" } }
        } }
        div.night { p data-is="none" hidden {} ul.list data-is="list" {} }
        div.under { div { p.foot data-is="foot" {} p.told data-is="told" role="status" { "On its way" } } div.row data-is="row" { button type="button" data-is="a" hidden {} button type="button" data-is="b" hidden {} } }
    }
    script type="font/woff2" data-is="letters" { (B64.encode(include_bytes!("ui/display.woff2"))) }
    script type="module" { (Html::from_already_escaped_const(include_str!("ui/card.js"))) } }
} }.into_string());

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{market::{Line, Team}, orders::Clock};
    const NOW_: i64 = 1_798_045_200_000;
    const C: Clock = Clock { now: NOW_, pace: 1.0 };
    fn to(slug: &str, pick: &str) -> Value { json!({ "cat": "nba", "league": "nba", "event": "nba-cha-orl", "slug": slug, "title": "Hornets at Magic", "pick": pick, "long": true, "start": NOW_ + 3_600_000, "rate": 0.0695, "tick": 0.01, "game": true }) }
    /// An order as it is on disk, with whatever this test changes.
    fn order(to: Value, change: Value) -> Order {
        let mut o = json!({ "id": "0123456789ab", "buy": true, "how": "now", "shares": 46.83, "price": 0.42, "at": NOW_ - 1000, "ends": 0, "fresh": 0, "got": { "shares": 46.83, "usd": 18.73, "fee": 0.78 }, "basis": 0.0, "part": null, "n": 1, "moves": 0, "no": 0, "goal": null, "ahead": null, "book": false, "again": false, "quit": null, "out": 0, "next": 0, "tries": 0, "end": NOW_, "note": "Bought 46.83 shares of Hornets at 40¢. That’s $19.51 with the fee." });
        for x in [to, change] { for (k, v) in x.as_object().unwrap() { o[k] = v.clone() } }
        serde_json::from_value(o).unwrap()
    }
    fn holds(to: Value, shares: f64, cost: f64) -> Real {
        let mut b = json!({ "shares": shares, "cost": cost, "at": NOW_, "low": null });
        for (k, v) in to.as_object().unwrap() { b[k] = v.clone() }
        let mut a = Real::practice(10_000.0, C);
        a.at = NOW_;
        a.marks.insert(to["slug"].as_str().unwrap().into(), 0.4);
        a.bets.push(serde_json::from_value(b).unwrap());
        a
    }
    fn game(us: u32, them: u32, period: &str) -> Event {
        let t = |name: &str, home: bool, n: u32| Team { name: name.into(), home, points: Some(n), ..Team::default() };
        Event { id: "nba-cha-orl".into(), title: "Hornets at Magic".into(), cat: "nba", league: "nba".into(), start: NOW_ - 1, end: None, game: true, score: None, period: Some(period.into()), lines: vec![Line { slug: "aec-g".into(), name: String::new(), bid: Some(0.4), ask: Some(0.41), fee: 0.0695, tick: 0.01, desc: String::new(), long: t("Hornets", false, us), short: t("Magic", true, them) }] }
    }
    fn says(t: &Value) -> [&str; 5] { [t["when"].as_str().unwrap(), t["text"].as_str().unwrap(), t["stub"]["top"].as_str().unwrap(), t["stub"]["big"].as_str().unwrap(), t["stub"]["low"].as_str().unwrap()] }

    #[test]
    fn only_who_can_draw_a_card_hears_of_one() {
        let hi = |name: &str, kinds: Value| json!({ "method": "initialize", "params": { "clientInfo": { "name": name }, "capabilities": { "extensions": { (UI): { "mimeTypes": kinds } } } } });
        let none = HeaderMap::new();
        assert_eq!([draws(&none, &hi("claude-ai", json!([KIND]))), draws(&none, &hi("claude-code", json!([KIND]))), draws(&none, &hi("local-agent-mode-willcall", json!([KIND]))), draws(&none, &hi("claude-ai", json!(["text/html"]))), draws(&none, &json!({ "method": "initialize", "params": { "capabilities": {} } })), draws(&none, &json!({ "method": "tools/list" }))],
            [Draws::Full, Draws::Bare, Draws::Bare, Draws::No, Draws::No, Draws::No]);
        // A header brings it back, and a made-up one is nothing.
        let h = badge(&hi("claude-ai", json!([KIND])));
        assert_eq!((draws(&h, &json!({ "method": "tools/list" })), badge(&json!({ "method": "initialize" })).len()), (Draws::Full, 0));
        let odd: HeaderMap = [(axum::http::HeaderName::from_static(BACK), HeaderValue::from_static("something-else"))].into_iter().collect();
        assert_eq!(draws(&odd, &json!({ "method": "tools/list" })), Draws::No);
        // The newest protocol says it in every message.
        assert_eq!(draws(&none, &json!({ "method": "tools/list", "params": { "_meta": { "io.modelcontextprotocol/clientCapabilities": { "extensions": { (UI): { "mimeTypes": [KIND] } } }, "io.modelcontextprotocol/clientInfo": { "name": "x" } } } })), Draws::Full);
        assert_eq!(able(Draws::No), json!({ "tools": {} }));
    }
    #[test]
    fn the_address_is_ours_or_nothing() {
        let read = |u: &str, new: bool| answer("resources/read", &json!({ "uri": u }), new).unwrap();
        let page = read(&URI, true).unwrap();
        assert!(page["contents"][0]["uri"] == **URI && page["contents"][0]["mimeType"] == KIND && page["ttlMs"].is_number());
        assert_eq!(read("ui://card/0.1.9", false).unwrap()["contents"][0]["text"], **PAGE);
        for u in ["", "ui://card/", "ui://card/../x", "ui://other/1", "file:///etc/passwd", "ui://card/<script>", "UI://CARD/1"] { assert_eq!((read(u, false), read(u, true)), (Err(-32002), Err(-32602)), "{u}") }
        assert!(answer("resources/read", &json!({}), false).unwrap().is_err() && answer("prompts/list", &json!({}), false).is_none());
    }
    #[test]
    fn the_page_fetches_nothing_and_writes_everything_as_text() {
        let (p, js) = (PAGE.as_str(), include_str!("ui/card.js"));
        assert_eq!((p.matches("</script").count(), p.matches("</style").count(), js.contains("</"), include_str!("ui/card.css").contains("</")), (2, 1, false, false));
        for x in ["innerHTML", "outerHTML", "insertAdjacent", "document.write", "DOMParser", "eval(", "Function(", "import(", "fetch(", "XMLHttp", "WebSocket", "localStorage", "cookie", "srcdoc"] { assert!(!js.contains(x), "{x}") }
        let urls: Vec<&str> = p.match_indices("://").map(|(i, _)| p[..i].rsplit(|c: char| !c.is_ascii_alphanumeric()).next().unwrap()).collect();
        assert!(urls.iter().all(|x| *x == "http") && p.matches("http://").count() == p.matches("http://www.w3.org/2000/svg").count(), "{urls:?}");
        for x in ["Claude", "Anthropic"] { assert!(!p.contains(x), "{x}") }
    }
    #[test]
    fn a_card_has_no_way_to_bet() {
        let me = include_str!("cards.rs").split("#[cfg(test)]").next().unwrap();
        for w in ["try_out", "take_out", "halt(", "begin(", "resume(", "allow(", "set_limits", "start_over", "suggest(", "vault", "way_in"] { assert!(!me.contains(w), "{w}") }
        let js = include_str!("ui/card.js");
        let calls: Vec<&str> = js.match_indices("use('").map(|(i, _)| js[i + 5..].split('\'').next().unwrap()).collect();
        assert_eq!(calls, ["ticket_now", "practice_cash_out", "leave_line"]);
    }
    #[test]
    fn before_the_game() {
        let (o, a) = (order(to("aec-g", "Hornets"), json!({ "why": "Rested, and the Magic played last night." })), holds(to("aec-g", "Hornets"), 46.83, 19.51));
        let t = ticket(&a, "", &o, None, None, NOW_);
        assert_eq!(says(&t), ["Tips off 1:00 PM", "They have to win about 4 times in 10 for you to break even.", "pays", "$46.83", "cost $19.51"]);
        assert_eq!((t["sell"]["press"].as_str(), t["sell"]["sure"].as_str(), t["label"].as_str(), t["why"].as_str()), (Some("Cash out $17.95"), Some("You’d get about $17.95 back. It cost $19.51."), Some(""), Some("Rested, and the Magic played last night.")));
        assert_eq!((t["foot"].as_str(), t["odds"].is_null(), t["again"].as_i64()), (Some("Price from 12:00 PM, New York time."), true, Some(3600)));
        assert_eq!(t["sides"].as_array().unwrap().iter().map(|s| (s["name"].as_str().unwrap(), s["ours"] == true, s["points"].is_null())).collect::<Vec<_>>(), [("Hornets", true, true), ("Magic", false, true)]);
        // A spread says what it takes, and the label what was picked.
        let t = ticket(&holds(to("asc-g-pos-3pt5", "Hornets +3.5"), 46.83, 19.51), "", &order(to("asc-g-pos-3pt5", "Hornets +3.5"), json!({})), None, None, NOW_);
        assert_eq!((t["text"].as_str(), t["label"].as_str(), t["sides"][0]["ours"] == true), (Some("They can lose by up to 3 and it still wins. That has to happen about 4 times in 10 for you to break even."), Some("Hornets +3.5"), true));
        // A sure thing isn't 10 times in 10.
        let t = ticket(&holds(to("aec-g", "Hornets"), 20.0, 19.4), "", &order(to("aec-g", "Hornets"), json!({ "got": { "shares": 20.0, "usd": 19.36, "fee": 0.04 } })), None, None, NOW_);
        assert_eq!(t["text"], "They have to win about 97 times in 100 for you to break even.");
    }
    #[test]
    fn while_it_is_on() {
        let (o, a) = (order(to("aec-g", "Hornets"), json!({})), holds(to("aec-g", "Hornets"), 46.83, 19.51));
        let on = NOW_ + 7_200_000;
        let t = ticket(&a, "", &o, Some(&game(88, 82, "Q3 5:36")), None, on);
        assert_eq!((t["when"].as_str(), t["live"] == true, t["lead"].as_str(), t["text"].as_str(), t["good"] == true, t["again"].as_i64()), (Some("3rd quarter, 5:36 left"), true, Some("Up 6."), Some("They have to stay in front."), true, Some(30)));
        assert_eq!((t["odds"]["left"].as_str(), t["odds"]["right"].as_str(), t["sides"][0]["points"].as_i64()), (Some("The price says 40%"), Some("You break even at 42%"), Some(88)));
        // Over, and not paid yet: nothing to sell, and it still looks now and then.
        let t = ticket(&a, "", &o, Some(&game(108, 101, "Final")), None, on);
        assert_eq!((t["when"].as_str(), t["text"].as_str(), t["sell"].is_null(), t["odds"].is_null(), t["again"].as_i64()), (Some("Final"), Some("It looks like it won. It counts once Polymarket settles the game."), true, true, Some(300)));
        // It started, and nobody says how it's going.
        assert_eq!(ticket(&a, "", &o, None, None, on)["text"], "They have to win. There’s no score to show right now.");
        // Moved since the bet, or begun early: the list knows, and the ticket goes by it.
        let mut g = game(0, 0, "Q1 9:00");
        g.start = NOW_ + 7_200_000;
        let o = order(to("aec-g", "Hornets"), json!({ "why": "Rested." }));
        let t = ticket(&a, "", &o, Some(&g), None, NOW_);
        assert_eq!((t["odds"]["left"].as_str(), t["why"].is_null()), (Some("The price says 40%"), true));
        // Not begun: the list has no clock and no points.
        (g.period, g.lines[0].long.points, g.lines[0].short.points) = (None, None, None);
        let t = ticket(&a, "", &o, Some(&g), None, NOW_);
        assert_eq!((t["when"].as_str(), t["odds"].is_null(), t["live"] == true, t["why"].as_str()), (Some("Tips off 2:00 PM"), true, false, Some("Rested.")));
    }
    #[test]
    fn nobody_sells_what_they_may_not() {
        let (o, a) = (order(to("aec-g", "Hornets"), json!({})), holds(to("aec-g", "Hornets"), 46.83, 19.51));
        let sell = |own: &str, f: fn(&mut Real)| { let mut a = a.clone(); f(&mut a); !ticket(&a, own, &o, None, None, NOW_)["sell"].is_null() };
        assert!(sell("", |_| {}) && !sell("Codex", |_| {}) && !sell("", |a| a.on = false) && !sell("", |a| a.marks.clear()));
        assert!(!sell("", |a| a.orders.push(order(to("aec-g", "Hornets"), json!({ "id": "x", "end": null })))));
        assert_eq!(ticket(&a, "Codex", &o, None, None, NOW_)["foot"], "From Codex’s own practice account. Price from 12:00 PM, New York time.");
        // Two bets on the same side are two tickets, and one way out.
        let t = ticket(&holds(to("aec-g", "Hornets"), 96.83, 40.01), "", &o, None, None, NOW_);
        assert_eq!((t["stub"]["big"].as_str(), t["sell"]["press"].as_str()), (Some("$46.83"), Some("Cash out all of it")));
        assert_eq!(t["sell"]["sure"], "You have more on this than one ticket. Cashing out sells all 96.83 shares for about $37.12. They cost $40.01.");
    }
    #[test]
    fn how_it_ended() {
        let o = order(to("aec-g", "Hornets"), json!({}));
        let end = |paid: Option<f64>, shares: f64, spent: f64, back: f64| { let mut a = Real::practice(10_000.0, C); a.history.past.push(serde_json::from_value(json!({ "cat": "nba", "event": "nba-cha-orl", "slug": "aec-g", "title": "Hornets at Magic", "pick": "Hornets", "at": NOW_, "end": NOW_ + 9_000_000, "paid": paid, "shares": shares, "spent": spent, "fee": 0.0, "back": back, "line": 0.0, "saved": 0.0, "said": [] })).unwrap()); ticket(&a, "", &o, Some(&game(108, 101, "Final")), None, NOW_ + 9_000_000) };
        let t = end(Some(1.0), 46.83, 19.51, 46.83);
        assert_eq!((says(&t), t["stamp"].as_str(), t["again"].as_i64(), t["foot"].as_str(), t["sides"][0]["points"].as_i64()), (["Final", "$19.51 on Hornets came back as $46.83. At that price they win about 4 times in 10, so some of it is luck.", "came back", "$46.83", "cost $19.51"], Some("Won"), Some(0), Some("Ended 2:30 PM, New York time."), Some(108)));
        let t = end(Some(0.0), 46.83, 19.51, 0.0);
        assert_eq!((says(&t), t["stamp"].as_str()), (["Final", "$19.51 on Hornets didn’t come back. At that price they lose about 6 times in 10, so one loss doesn’t make it a bad pick.", "came back", "$0", "cost $19.51"], Some("Lost")));
        assert_eq!(end(Some(0.5), 46.83, 19.51, 23.42)["stamp"], "Called off");
        // Part of a bigger bet only gets its own part.
        assert_eq!(end(Some(1.0), 93.66, 39.02, 93.66)["stub"]["big"], "$46.83");
        let t = end(None, 46.83, 19.51, 17.72);
        assert_eq!((says(&t), t["stamp"].as_str(), t["sides"][0]["points"].is_null()), (["Cashed out", "You sold before the end, for $1.79 less than it cost.", "came back", "$17.72", "cost $19.51"], Some("Sold"), true));
        // The sale has a ticket of its own, with the words the tool gave.
        let mut a = Real::practice(10_000.0, C);
        a.history.past.push(serde_json::from_value(json!({ "cat": "nba", "event": "nba-cha-orl", "slug": "aec-g", "title": "Hornets at Magic", "pick": "Hornets", "at": NOW_ - 9_000_000, "end": NOW_, "paid": null, "shares": 46.83, "spent": 19.51, "fee": 0.0, "back": 17.72, "line": 0.0, "saved": 0.0, "said": [] })).unwrap());
        let t = ticket(&a, "", &order(to("aec-g", "Hornets"), json!({ "buy": false, "got": { "shares": 46.83, "usd": 18.5, "fee": 0.78 }, "note": "Sold 46.83 shares of Hornets at 39.5¢." })), None, None, NOW_);
        assert_eq!((says(&t), t["stamp"].as_str(), t["sell"].is_null()), (["Cashed out", "Sold 46.83 shares of Hornets at 39.5¢.", "came back", "$17.72", "cost $19.51"], Some("Sold"), true));
    }
    #[test]
    fn nothing_bought_yet() {
        let (a, none) = (Real::practice(10_000.0, C), json!({ "shares": 0.0, "usd": 0.0, "fee": 0.0 }));
        let part = json!({ "send": { "key": "k", "slug": "aec-g", "long": true, "buy": true, "shares": 50.0, "price": 0.39, "life": { "Until": NOW_ + 3_600_000 }, "human": true }, "at": NOW_, "last": NOW_, "sent": 1, "id": "p-1", "lost": false, "got": none, "had": 0.0 });
        let line = |change: Value, place: Option<(f64, f64)>| { let mut x = json!({ "how": "line", "shares": 50.0, "price": 0.39, "ends": NOW_ + 3_600_000, "end": null, "note": "", "got": none, "part": part }); for (k, v) in change.as_object().unwrap() { x[k] = v.clone() } ticket(&a, "", &order(to("aec-g", "Hornets"), x), None, place, NOW_) };
        let t = line(json!({}), Some((2400.0, 5000.0)));
        assert_eq!((says(&t), t["line"]["text"].as_str(), t["leave"] == true, t["again"].as_i64()), (["Tips off 1:00 PM", "50 shares waiting at 39¢, until 1:00 PM.", "would pay", "$50", "for up to $19.50"], Some("2,400 shares go before yours. It was 5,000."), true, Some(60)));
        assert_eq!(line(json!({}), Some((0.0, 5000.0)))["line"]["text"], "You’re next. The next shares sold at this price are yours.");
        assert_eq!((line(json!({ "quit": "You took it out of the line." }), None)["when"].as_str(), t["foot"].as_str()), (Some("Leaving the line"), Some("As of 12:00 PM, New York time.")));
        let t = line(json!({ "how": "now", "part": null, "price": 0.42 }), None);
        assert_eq!((t["text"].as_str(), t["again"].as_i64()), (Some("The price is slow to come. This bet goes in as soon as it does, or it’s dropped."), Some(5)));
        let t = line(json!({ "how": "now", "part": null, "end": NOW_, "note": "Didn’t buy Hornets. Nobody was selling anymore at 42¢ or less." }), None);
        assert_eq!((says(&t), t["again"].as_i64()), (["Not bought", "Didn’t buy Hornets. Nobody was selling anymore at 42¢ or less.", "cost", "$0", "nothing was bought"], Some(0)));
        assert!(include_str!("agents.rs").contains(&format!("\"{AGENT} of the line.\"")));
        assert_eq!(line(json!({ "part": null, "end": NOW_, "note": "Didn’t buy Hornets. An agent of yours took it out of the line." }), None)["text"], "Didn’t buy Hornets. It was taken out of the line.");
    }
    #[test]
    fn the_next_games() {
        let mut g = game(0, 0, "x");
        (g.period, g.start) = (None, NOW_ + 3_600_000);
        let two = |t: &Value| t["sides"].as_array().unwrap().iter().map(|s| ["name", "price", "pays", "says"].map(|k| s[k].as_str().unwrap().to_string()).join(" | ")).collect::<Vec<_>>();
        let t = evening(&g, |_, _| None, NOW_).unwrap();
        assert_eq!((t["when"].as_str(), t["live"] == true), (Some("Tips off 1:00 PM"), false));
        assert_eq!(two(&t), ["Hornets | 41¢ | pays $47 | Put $20 of practice money on the Hornets to beat the Magic.", "Magic | 60¢ | pays $32 | Put $20 of practice money on the Magic to beat the Hornets."]);
        // A newer price wins. A school has no “the”. And with a side nobody sells, there's nothing to press.
        assert!(two(&evening(&g, |_, long| Some(if long { 0.3 } else { 0.71 }), NOW_).unwrap())[0].starts_with("Hornets | 30¢ | pays $64 | "));
        assert!(two(&evening(&Event { cat: "cbb", ..g.clone() }, |_, _| None, NOW_).unwrap())[0].ends_with("Put $20 of practice money on Hornets to beat Magic."));
        g.lines[0].bid = None;
        assert!(evening(&g, |_, _| None, NOW_).is_none());
    }
    #[test]
    fn a_question_and_an_address_that_tries_something() {
        let ask = json!({ "cat": "politics", "league": "", "event": "fed-jan", "slug": "rdc-fed-jan", "title": "Will the Fed cut rates in January?", "pick": "Yes", "long": true, "start": NOW_ - 5, "rate": 0.05, "tick": 0.01, "game": false });
        let t = ticket(&holds(ask.clone(), 46.83, 14.0), "", &order(ask.clone(), json!({ "got": { "shares": 46.83, "usd": 13.5, "fee": 0.5 } })), None, None, NOW_);
        assert_eq!((t["when"].as_str(), t["text"].as_str(), t["label"].as_str(), t["sides"][0]["name"].as_str(), t["sides"][0]["face"]["w"].as_str()), (Some("Not decided yet"), Some("“Yes” has to be right about 3 times in 10 for you to break even."), Some("Yes"), Some("Will the Fed cut rates in January?"), Some("YES")));
        assert!(t["url"].as_str().unwrap().ends_with("/market/politics/fed-jan/rdc-fed-jan"));
        for bad in ["../../quit", "a/b", "x?y=1", "x#y", "", "\"><script>"] { let mut x = ask.clone(); x["slug"] = json!(bad); assert_eq!(ticket(&holds(x.clone(), 1.0, 0.3), "", &order(x, json!({})), None, None, NOW_)["url"], place::site(), "{bad}") }
        assert_eq!(brief(&"x".repeat(200)).chars().count(), 140);
    }
}
