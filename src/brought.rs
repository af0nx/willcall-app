//! A whole list of real bets at once. The rows wait here until the person says yes, and then the notebook tells them if they were good, or lucky.
//! Nothing in this file can send an order, and what an agent hands over doesn't count before that yes.
use crate::{agents::tool as tool_of, bring::{self, Cells, End, KINDS, Kind, List, Opts, Row, Style}, honest::Answer, market::{clean, lock}, office::{App, Out, Press, no, read, say, write}, orders::{cents, count, money}, pages::{gain, shell, stranger}, place::{self, NAME}, results::{ENOUGH, Word, often}, scores, time, tonight::portrait};
use axum::{Json, Router, body::Bytes, extract::{DefaultBodyLimit, Query, State}, http::HeaderMap, response::{IntoResponse, Response}, routing::{get, post}};
use maud::{Html, html};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, BTreeSet, HashMap, HashSet}, sync::Mutex};

const FILE: &str = "brought.json";
/// What an agent can hand over at a time, and what can wait from all of them.
const AT_ONCE: usize = 200;
const WAIT: usize = 2000;
/// Rows on a page.
const SHOWN: usize = 100;

/* ---------- what waits ---------- */
/// One list, and what the person said about its rows. A row is known by its place in the list, so nothing leaves it before all of it does.
#[derive(Serialize, Deserialize, Clone, Default)]
struct Pile { id: i64, /* the agent that handed it over. Empty: the person brought it */ by: String, list: List, #[serde(default)] opts: Opts, /* rows they wrote again */ #[serde(default)] fixed: BTreeMap<usize, Cells>, #[serde(default)] out: BTreeSet<usize>, /* another bet, although it looks the same */ #[serde(default)] keep: BTreeSet<usize>, /* in the notebook since */ #[serde(default)] done: BTreeSet<usize> }
#[derive(Serialize, Deserialize, Default)]
struct Piles { v: u32, list: Vec<Pile> }
#[derive(Default)]
pub struct Desk(Mutex<Vec<Pile>>);
impl Desk {
    pub fn load(&self) -> Result<(), String> { let p = read::<Piles>(FILE)?.unwrap_or_default(); if p.v > 1 { return Err(format!("{}: {}", place::folder().join(FILE).display(), crate::office::LATER)) } *lock(&self.0) = p.list; Ok(()) }
    fn see(&self) -> Vec<Pile> { lock(&self.0).clone() }
    /// It's on disk before the page says so, because fixing rows is work.
    fn change<T>(&self, f: impl FnOnce(&mut Vec<Pile>) -> Result<T, String>) -> Result<T, String> {
        let mut l = lock(&self.0);
        let mut new = l.clone();
        let r = f(&mut new)?;
        tokio::task::block_in_place(|| write(FILE, &serde_json::to_vec(&json!({ "v": 1, "list": new })).unwrap_or_default())).map_err(|_| "We couldn’t write that to disk, so nothing changed.")?;
        *l = new;
        Ok(r)
    }
    fn pile<T>(&self, id: i64, f: impl FnOnce(&mut Pile) -> Result<T, String>) -> Result<T, String> { self.change(|l| f(l.iter_mut().find(|p| p.id == id).ok_or("That list isn’t waiting anymore.")?)) }
}
/// What becomes of a row if they say yes now.
#[derive(Clone, Debug, PartialEq)]
enum Is { New, /* it's in the notebook, open, and this says how it ended */ Ends(String), Old, /* the same as the row on this line */ Twice(usize), /* the same as one from somewhere else, but for a day */ Like(Option<i64>), /* it belongs to another row, or to no bet */ Part, Out, Bad }
struct Seen { pile: i64, i: usize, line: usize, by: String, raw: String, row: Result<Row, String>, is: Is }
fn today() -> i64 { time::et(time::now()).n }
fn raw(l: &List, i: usize) -> String { l.rows.get(i).map_or(String::new(), |r| bring::line(&r.1.iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "), 160)) }
/// Every row that waits, read again from what they brought. `known`: what's in the notebook, oldest first.
fn look(l: &[Pile], known: &[(String, String, String, bool)], today: i64) -> (Vec<Seen>, Vec<Style>) {
    let (mut o, mut styles) = (vec![], vec![]);
    let (mut have, mut used): (HashMap<&str, Vec<&(String, String, String, bool)>>, HashSet<&str>) = (HashMap::new(), HashSet::new());
    for k in known { have.entry(&k.1).or_default().push(k); if !k.2.is_empty() { have.entry(&k.2).or_default().push(k) } }
    let mut seen: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    // One place writes the day of the game and another the day it paid, and two places with the same bet can't prove it twice.
    let part = |k: &str| k.split_once('|').map(|(d, x)| (d.parse::<i64>().ok(), x.to_string())).unwrap_or_default();
    let mut close: HashMap<String, Vec<(Option<i64>, i64, String, String)>> = HashMap::new();
    for k in known { let (d, x) = part(&k.1); close.entry(x).or_default().push((d, 0, k.0.clone(), k.2.clone())) }
    for p in l {
        let (rows, s) = bring::rows(&p.list, &p.opts, today);
        // A row they wrote themselves reads the way they typed it, whatever the rest of the list does.
        let again = |c: &Cells| { let one = bring::style(std::slice::from_ref(c), &Opts::default(), today); bring::read(c, &one, &Opts::default(), today) };
        for (i, r) in rows.into_iter().enumerate().filter(|x| !p.done.contains(&x.0)) {
            let (line, row) = (p.list.rows[i].0, p.fixed.get(&i).map_or(r, again));
            let is = match &row {
                _ if s.with.contains(&i) => Is::Part, _ if p.out.contains(&i) => Is::Out, Err(_) => Is::Bad,
                Ok(r) => { let (key, fits) = (r.key(), |id: &str| id.is_empty() || r.id.is_empty() || id == r.id);
                    let old = have.get(r.id.as_str()).filter(|_| !r.id.is_empty()).into_iter().chain(have.get(key.as_str())).flatten().find(|k| !used.contains(k.0.as_str()) && fits(&k.2));
                    let twin = seen.get(&key).and_then(|l| l.iter().find(|x| fits(&x.1)).map(|x| x.0));
                    let (day, rest) = part(&key);
                    let like = close.get(&rest).and_then(|l| l.iter().find(|x| x.1 != p.id && !used.contains(x.2.as_str()) && fits(&x.3) && day.zip(x.0).is_none_or(|(a, b)| (a - b).abs() <= 1))).map(|x| x.0);
                    seen.entry(key).or_default().push((line, r.id.clone()));
                    let is = match (old, twin, like) { (Some(k), ..) => { used.insert(&k.0); if k.3 && r.end != End::Open { Is::Ends(k.0.clone()) } else { Is::Old } } _ if p.keep.contains(&i) => Is::New, (_, Some(n), _) => Is::Twice(n), (_, _, Some(d)) => Is::Like(d), _ => Is::New };
                    if is == Is::New { close.entry(rest).or_default().push((day, p.id, String::new(), r.id.clone())) }
                    is }
            };
            o.push(Seen { pile: p.id, i, line, by: p.by.clone(), raw: raw(&p.list, i), row, is });
        }
        styles.push(s);
    }
    (o, styles)
}
fn seen(e: &App) -> (Vec<Pile>, Vec<Seen>, Vec<Style>) { let l = e.notes.desk.see(); let (o, s) = if l.is_empty() { (vec![], vec![]) } else { tokio::task::block_in_place(|| look(&l, &e.notes.known(), today())) }; (l, o, s) }

/* ---------- buttons ---------- */
type St = State<App>;
fn go(to: &str) -> Out { Ok(Json(json!({ "go": to })).into_response()) }
fn next(l: &[Pile]) -> i64 { l.iter().map(|p| p.id).max().unwrap_or(0).max(time::now()) + 1 }
const CHECK: &str = "/notebook/check";
/// Whatever they pasted or dropped, byte by byte, because only the bytes say what a file is. A new list takes the place of one they never finished.
async fn take(State(e): St, _: Press, b: Bytes) -> Out {
    let list = tokio::task::block_in_place(|| bring::open(&b))?;
    e.notes.desk.change(|l| { l.retain(|p| !p.by.is_empty()); let id = next(l); l.insert(0, Pile { id, list, ..Pile::default() }); Ok(()) })?;
    go(CHECK)
}
#[derive(Deserialize)]
struct One { pile: i64, row: usize }
/// Leave a row out, or put it back.
async fn leave(State(e): St, _: Press, Json(b): Json<One>) -> Out { let out = e.notes.desk.pile(b.pile, |p| { let was = p.out.remove(&b.row); if !was { p.out.insert(b.row); } Ok(!was) })?; say(if out { "Left out." } else { "Back in." }) }
/// Leaves out all that can't be read, at once: a page someone copied has more than bets in it.
async fn rest(State(e): St, _: Press) -> Out { let (_, l, _) = seen(&e); e.notes.desk.change(|p| { for x in l.iter().filter(|x| x.is == Is::Bad) { if let Some(p) = p.iter_mut().find(|p| p.id == x.pile) { p.out.insert(x.i); } } Ok(()) })?; say("Left out.") }
async fn keep(State(e): St, _: Press, Json(b): Json<One>) -> Out { e.notes.desk.pile(b.pile, |p| { p.keep.insert(b.row); Ok(()) })?; say("Both count, then.") }
#[derive(Deserialize)]
struct Fixed { pile: i64, row: usize, #[serde(flatten)] cells: HashMap<String, String> }
/// A row they wrote again. Only a row we can read takes its place.
async fn fix(State(e): St, _: Press, Json(b): Json<Fixed>) -> Out {
    let c: Cells = KINDS.iter().filter_map(|(k, _)| Some((*k, b.cells.get(&word(*k)).map(|x| clean(x)).filter(|x| !x.is_empty())?))).collect();
    let o = Opts::default();
    bring::read(&c, &bring::style(std::slice::from_ref(&c), &o, today()), &o, today())?;
    e.notes.desk.pile(b.pile, |p| { if b.row >= p.list.rows.len() { return Err("That row isn’t here anymore.".into()) } p.out.remove(&b.row); p.fixed.insert(b.row, c); Ok(()) })?;
    go(CHECK)
}
#[derive(Deserialize)]
struct About { pile: i64, #[serde(default)] first: Option<bool>, #[serde(default)] shares: Option<bool>, #[serde(default)] unit: Option<f64>, #[serde(default)] inside: Option<bool>, #[serde(default)] lost: Option<bool> }
/// One answer about the whole list, and all of it is read again.
async fn about(State(e): St, _: Press, Json(b): Json<About>) -> Out {
    if b.unit.is_some_and(|u| !(0.01..=100_000.0).contains(&u)) { return Err(no("A unit is some dollars: 25, for example.")) }
    e.notes.desk.pile(b.pile, |p| { let o = &mut p.opts; (o.first, o.shares, o.unit, o.inside, o.lost) = (b.first.or(o.first), b.shares.or(o.shares), b.unit.or(o.unit), b.inside.unwrap_or(o.inside), b.lost.unwrap_or(o.lost)); Ok(()) })?;
    say("Read again.")
}
#[derive(Deserialize)]
struct Columns { pile: i64, #[serde(flatten)] cols: HashMap<String, Value> }
async fn columns(State(e): St, _: Press, Json(b): Json<Columns>) -> Out {
    e.notes.desk.pile(b.pile, |p| { for (i, k) in p.list.cols.iter_mut().enumerate() { if let Some(x) = b.cols.get(&format!("c{i}")).and_then(|x| serde_json::from_value::<Kind>(x.clone()).ok()) { *k = x } } Ok(()) })?;
    say("Read again.")
}
async fn drop_it(State(e): St, _: Press) -> Out { e.notes.desk.change(|l| { l.clear(); Ok(()) })?; go("/notebook") }
/// Their yes. What couldn't be read stays, and everything else is in the notebook or was left out.
async fn save(State(e): St, _: Press) -> Out {
    let (_, l, _) = seen(&e);
    let mut new: Vec<(&Row, &str)> = l.iter().filter(|x| x.is == Is::New).filter_map(|x| Some((x.row.as_ref().ok()?, x.by.as_str()))).collect();
    let ends: Vec<(&str, &Row)> = l.iter().filter_map(|x| match (&x.is, &x.row) { (Is::Ends(id), Ok(r)) => Some((id.as_str(), r)), _ => None }).collect();
    // Many places put the newest first.
    let days: Vec<i64> = new.iter().filter_map(|x| x.0.day).collect();
    if days.first() > days.last() { new.reverse() }
    if new.is_empty() && ends.is_empty() { return Err(no("There’s nothing new here to write down.")) }
    e.notes.bring(&new, &ends, time::now())?;
    e.notes.desk.change(|p| { for x in l.iter().filter(|x| x.is != Is::Bad) { if let Some(p) = p.iter_mut().find(|p| p.id == x.pile) { p.done.insert(x.i); } } p.retain(|p| p.done.len() < p.list.rows.len()); Ok(()) })?;
    go("/notebook/luck")
}

/* ---------- what an agent can do ---------- */
/// The parts of a row, as an agent reads them off a picture. Everything is text, the way it was on the screen.
const PARTS: [(&str, Kind); 12] = [("day", Kind::Day), ("game", Kind::Game), ("pick", Kind::Pick), ("sport", Kind::Sport), ("price", Kind::Price), ("shares", Kind::Shares), ("paid", Kind::Cost), ("fee", Kind::Fee), ("result", Kind::Result), ("came_back", Kind::Back), ("profit", Kind::Made), ("during_game", Kind::Live)];
pub fn described() -> Value { tool_of("bring_bets", "Hand over real bets from pictures", "NOT a bet. It buys and sells nothing. When the customer shows you screenshots of bets they really made, anywhere, and asks for them in their notebook, read the pictures and hand the rows over here, up to 200 at a time. Copy what you see, sign and all, and leave out what you can’t read. Never guess an amount, a price or how a bet ended, and never fill a gap by calculating it. The rows wait on the Notebook page, and nothing counts until the customer looks at them and says yes there. You can’t change or remove a row after that. Before you ask for pictures, tell them that what they show you goes to the company that runs you, and that a list they paste on the Notebook page stays on their computer.",
    json!({ "bets": { "type": "array", "maxItems": AT_ONCE, "description": "One object for each bet, with only what you can read. Leave out what you can’t.", "items": { "type": "object", "properties": { "day": { "type": "string", "description": "2026-12-23, the day of the game if you see it" }, "game": { "type": "string", "description": "Hornets at Magic, or the question" }, "pick": { "type": "string", "description": "What they bought: Hornets, Over 220.5, Yes" }, "sport": { "type": "string" }, "price": { "type": "string", "description": "As it’s written: 41¢, -150, 1.91" }, "shares": { "type": "string" }, "paid": { "type": "string", "description": "Dollars they put in: $42.68" }, "fee": { "type": "string" }, "result": { "type": "string", "enum": ["won", "lost", "called off", "sold", "open"] }, "came_back": { "type": "string", "description": "All the dollars that came back" }, "profit": { "type": "string", "description": "Dollars won or lost: +$57.32" }, "during_game": { "type": "string", "enum": ["yes", "no"] } }, "additionalProperties": false } } }), &["bets"], Some(false)) }
/// Up to 200 rows from an agent. They wait for the person, and the ones that can't be read come straight back with the reason.
pub fn tool(e: &App, by: &str, a: &Value) -> Result<String, String> {
    let l = a["bets"].as_array().filter(|l| !l.is_empty()).ok_or("Missing: bets, a list with one object for each bet.")?;
    if l.len() > AT_ONCE { return Err(format!("That’s {} bets. Give up to {AT_ONCE} at a time, and call again for the rest.", l.len())) }
    let by = match clean(by) { s if s.is_empty() => "An agent".into(), s => s };
    let text = |v: &Value| match v { Value::String(s) => clean(s).chars().take(200).collect(), Value::Number(n) => n.to_string(), Value::Bool(b) => if *b { "yes".into() } else { "no".into() }, _ => String::new() };
    let rows: Vec<Vec<String>> = l.iter().map(|b| PARTS.iter().map(|(k, _)| text(&b[*k])).collect()).collect();
    let list = |rows: Vec<Vec<String>>| List { cols: PARTS.iter().map(|x| x.1).collect(), head: PARTS.iter().map(|x| x.0.replace('_', " ")).collect(), rows: rows.into_iter().enumerate().map(|(i, r)| (i + 1, r)).collect(), more: 0 };
    let read = bring::rows(&list(rows.clone()), &Opts::default(), today()).0;
    let bad: Vec<String> = read.iter().enumerate().filter_map(|(i, r)| Some(format!("- Row {}: {}", i + 1, r.as_ref().err()?))).collect();
    let good: Vec<Vec<String>> = rows.into_iter().zip(&read).filter(|x| x.1.is_ok()).map(|x| x.0).collect();
    let (n, mut same) = (good.len(), 0);
    if n > 0 { e.notes.desk.change(|l| {
        if l.iter().filter(|p| !p.by.is_empty()).map(|p| p.list.rows.len()).sum::<usize>() + n > WAIT { return Err(format!("{} rows from agents are waiting already. Ask the customer to look at them on the Notebook page first.", count(WAIT as f64))) }
        let id = next(l);
        // Agents ask again when an answer is slow. The very same rows from the same agent only wait once.
        let p = match l.iter_mut().position(|p| p.by == by) { Some(i) => &mut l[i], None => { l.push(Pile { id, by: by.clone(), list: list(vec![]), ..Pile::default() }); l.last_mut().ok_or("")? } };
        if p.list.rows.len() >= n && p.list.rows[p.list.rows.len() - n..].iter().map(|r| &r.1).eq(&good) { same = n } else { let from = p.list.rows.len(); p.list.rows.extend(good.into_iter().enumerate().map(|(i, r)| (from + i + 1, r))) }
        Ok(())
    })? }
    let first = match (n, same) { (0, _) => "None of these rows could be read, so nothing is waiting.".into(), (_, 0) => format!("{n} row{} wait{} for the customer. Nothing is in their notebook until they look at the rows and say yes, on the Notebook page: {}{CHECK}", if n == 1 { "" } else { "s" }, if n == 1 { "s" } else { "" }, place::site()), _ => "You handed over these same rows a moment ago, so nothing changed. They’re still waiting for the customer.".into() };
    Ok(if bad.is_empty() { first } else { format!("{first}\n{} couldn’t be read. Look at the picture again and hand over only these, or ask the customer. Don’t guess an amount or a price.\n{}", if bad.len() == 1 { "One row".into() } else { format!("{} rows", bad.len()) }, bad.join("\n")) })
}

/* ---------- pages ---------- */
fn some(n: usize, one: &str, many: &str) -> String { format!("{} {}", count(n as f64), if n == 1 { one } else { many }) }
fn style() -> Html { html! { link rel="stylesheet" href="/ui/bets.css"; } }
fn date(d: Option<i64>) -> String { d.map_or("No date".into(), |d| { let t = d * 86_400_000 + 17 * 3_600_000; if (today() - d).abs() < 330 { time::date(t) } else { format!("{}, {}", time::date(t), time::et(t).y) } }) }
/// Where a list comes in. On an empty notebook it's the first thing there.
pub fn door(first: bool) -> Html {
    html! { (style()) form.bring.stack #bring data-bring="/api/notebook/bring" {
        label { span { (if first { "Paste your bets here, or drop a file" } else { "Paste more bets, or drop a file" }) } textarea name="list" rows="6" spellcheck="false" autocomplete="off" placeholder="12/3 Lakers -150 $50 W\nHornets 41c 100 shares lost\nDec 9 Bills -3.5 -110 $25 W" {} }
        div.row { button.btn.go type="submit" { "Read my bets" } label.btn.choose { "Choose a file" input.sr type="file" accept=".csv,.tsv,.txt,.html,text/*"; } }
        p.note.bad role="alert" hidden {}
        p.sm.mut { "Rows copied from a spreadsheet, a CSV from any exchange or tracker, or lines you type. It’s read on this computer and goes nowhere else. You see every row before anything is written down." }
    } }
}
/// The other way in, for whoever only has pictures.
pub fn pictures() -> Html { html! { div.stack.tight { h3 { "Only have screenshots?" } p { "Polymarket US has no file with your bets. Give the pictures to your own AI agent and ask: “Read my bets and put them in my notebook.” The rows wait here for your yes." } p.sm.mut { "What you show an agent goes to the company that runs it. A list you paste here goes nowhere. " a href="/agents" { "Add an agent" } } } } }
/// On the notebook: what waits, and the way to the answer.
pub fn waiting(e: &App) -> Html {
    let (_, l, _) = seen(e);
    let n = |f: &dyn Fn(&Seen) -> bool| l.iter().filter(|x| f(x)).count();
    let (new, bad) = (n(&|x| matches!(x.is, Is::New | Is::Ends(_) | Is::Twice(_) | Is::Like(_))), n(&|x| x.is == Is::Bad));
    let by: BTreeSet<&str> = l.iter().filter(|x| !x.by.is_empty()).map(|x| x.by.as_str()).collect();
    html! { @if new + bad > 0 { (style()) div.waits { div { p.mid { (some(new + bad, "row waits", "rows wait")) " for your yes" } p { @if !by.is_empty() { "Handed over by " (by.into_iter().collect::<Vec<_>>().join(" and ")) ". " } @if new == 0 { "We couldn’t read " (if bad == 1 { "it" } else { "them" }) ". Fix " (if bad == 1 { "it" } else { "them" }) " or leave " (if bad == 1 { "it" } else { "them" }) " out." } @else { "Nothing is in your notebook until you’ve looked." } } } a.btn.go href=(CHECK) { "Look at " (if new + bad == 1 { "it" } else { "them" }) } } } }
}
fn how(r: &Row) -> &'static str { match r.end { End::Open => "Still open", End::Sold(_) => "Cashed out", End::Paid(p) if p > 0.995 => "Won", End::Paid(p) if p < 0.005 => "Lost", End::Paid(p) if (p * r.shares - r.cost).abs() < 0.02 => "Called off", End::Paid(_) => "Paid part" } }
/// Cents, or a part of a dollar, which is the same thing.
fn plain(r: &Row) -> bool { r.odds.is_empty() || r.odds.contains(['¢', 'c']) || r.odds.trim_start_matches('$').starts_with(['0', '.']) }
fn short(r: &Row) -> String { if plain(r) { cents((r.price * 1000.0).round() / 1000.0) } else { r.odds.clone() } }
/// The price as they wrote it, and what that is in cents.
fn odds(r: &Row) -> Html { let c = cents((r.price * 1000.0).round() / 1000.0); html! { @if plain(r) { (c) } @else { (r.odds) " " span.mut.sm { "is " (c) } } } }
fn button(to: &str, x: &Seen, what: &str) -> Html { html! { button.btn.small type="button" data-do={ "/api/notebook/bring/" (to) } data-body=(json!({ "pile": x.pile, "row": x.i })) { (what) } } }
fn fixer(x: &Seen) -> Html { html! { a.btn.small href={ (CHECK) "?fix=" (x.pile) "-" (x.i) "#fix" } { "Fix it" } } }
fn from(x: &Seen) -> Html { html! { @if x.by.is_empty() { "Line " (x.line) } @else { (x.by) ", row " (x.line) } } }
/// The names our cells have in JSON, which is what the fields of the form are called.
fn word(k: Kind) -> String { serde_json::to_value(k).ok().and_then(|v| v.as_str().map(Into::into)).unwrap_or_default() }
fn form(p: &Pile, x: &Seen) -> Html {
    let c = p.fixed.get(&x.i).cloned().unwrap_or_else(|| bring::cells(&List { rows: vec![p.list.rows[x.i].clone()], ..p.list.clone() }).remove(0));
    let r = x.row.as_ref().ok();
    // What we could read goes in as we read it, so they see what it became.
    let v = |k: Kind| match (k, r) { (Kind::Day, Some(r)) => r.day.map_or(String::new(), |d| { let (y, m, d) = time::civil(d); format!("{m}/{d}/{y}") }), (Kind::Cost, Some(r)) => count(r.cost - r.fee.unwrap_or(0.0)).replace(',', ""), (Kind::Price, _) if c.contains_key(&Kind::Act) => String::new(), (Kind::Shares, Some(r)) if c.contains_key(&Kind::Act) => count(r.shares).replace(',', ""), (Kind::Back, Some(Row { end: End::Sold(b), .. })) => count(*b).replace(',', ""), _ => c.get(&k).cloned().or_else(|| (k == Kind::Day).then(|| c.get(&Kind::Settled).or(c.get(&Kind::Placed)).cloned()).flatten()).or_else(|| (k == Kind::Cost).then(|| c.get(&Kind::Plain).cloned()).flatten()).unwrap_or_default() };
    let field = |k: Kind, name: &str, hint: &str| html! { label { (name) input data-j=(word(k)) value=(v(k)) placeholder=(hint) autocomplete="off" maxlength="120"; } };
    let was = r.map(how).unwrap_or("");
    html! { section.box.stack #fix { div { h2 { "Fix " (if x.by.is_empty() { format!("line {}", x.line) } else { format!("row {}", x.line) }) } p.raw.sm { (x.raw) } @if let Err(why) = &x.row { p.down { (why) } } }
        form.stack data-do="/api/notebook/bring/fix" data-body=(json!({ "pile": x.pile, "row": x.i })) {
            div.each { (field(Kind::Pick, "What you bet on", "Lakers")) (field(Kind::Game, "Game or question", "Lakers at Celtics")) (field(Kind::Day, "The day", "12/23/2026")) }
            div.each { (field(Kind::Price, "Price or odds", "-150 or 41¢")) (field(Kind::Cost, "Dollars you put in", "$50")) (field(Kind::Shares, "Shares, if you know", "")) (field(Kind::Fee, "Fee, if it was on top", "")) }
            div.each { label { "How it ended" select data-j="result" { @for (v, name) in [("won", "Won"), ("lost", "Lost"), ("called off", "Called off, money back"), ("sold", "Cashed out"), ("open", "Still open")] { option value=(v) selected[was == name || was == "Called off" && v == "called off" || was == "Cashed out" && v == "sold"] { (name) } } } } (field(Kind::Back, "What came back, if you cashed out", "")) (field(Kind::Sport, "Sport", "NBA")) }
            div.row { button.btn.go type="submit" { "Use this" } a.btn href=(CHECK) { "Go back" } }
        } } }
}
/// What only the person knows about a whole list. Each question is there when the list makes us ask it.
fn questions(p: &Pile, s: &Style, bad: usize) -> Html {
    let cells = bring::cells(&p.list);
    let any = |k: Kind| cells.iter().any(|c| c.contains_key(&k));
    let ask = |body: Value, what: &str| html! { button.btn.small type="button" data-do="/api/notebook/bring/about" data-body=({ let mut b = body; b["pile"] = json!(p.id); b }) { (what) } };
    let first = s.first == Some(true);
    html! {
        @if any(Kind::Plain) && p.list.cols.is_empty() { li { p { @match p.opts.shares { None => b { "Some numbers have nothing next to them. What are they?" }, Some(true) => { "Numbers with nothing next to them are " b { "shares" } "." }, Some(false) => { "Numbers with nothing next to them are " b { "dollars" } "." } } } div.row { @if p.opts.shares != Some(false) { (ask(json!({ "shares": false }), "They’re dollars")) } @if p.opts.shares != Some(true) { (ask(json!({ "shares": true }), "They’re shares")) } } } }
        @if any(Kind::Units) || any(Kind::Plus) { li { form.row data-do="/api/notebook/bring/about" data-body=(json!({ "pile": p.id })) { label { "One of your units is" span.unit { i { "$" } input data-j="unit:num" inputmode="decimal" autocomplete="off" required value=(p.opts.unit.map_or(String::new(), |u| count(u).replace(',', ""))); } } button.btn.small type="submit" { "Read it again" } } } }
        @if s.slashes { li { p { @match s.first { None => "Some days are written 12/3 and some 3/12.", Some(false) => { "Days are month first, so 12/3 is " b { "December 3" } "." }, Some(true) => { "Days are day first, so 3/12 is " b { "December 3" } "." } } } (ask(json!({ "first": !first }), if first { "They’re month first" } else { "They’re day first" })) } }
        @if any(Kind::Fee) && any(Kind::Cost) { li { p { @if p.opts.inside { "The fee is " b { "part of what you put in" } "." } @else { "When the numbers don’t say, the fee is " b { "on top of what you put in" } "." } } (ask(json!({ "inside": !p.opts.inside }), if p.opts.inside { "It’s on top" } else { "It’s part of it" })) } }
        @if s.alone > 0 { li { p { @if p.opts.lost { (some(s.alone, "bet has", "bets have")) " no row that says what came back, so " b { (if s.alone == 1 { "it lost" } else { "they lost" }) } "." } @else { (some(s.alone, "bet has", "bets have")) " no row that says what came back. If " (if s.alone == 1 { "it’s over, it" } else { "they’re over, they" }) " lost." } } (ask(json!({ "lost": !p.opts.lost }), match (p.opts.lost, s.alone) { (true, 1) => "It’s still open", (true, _) => "They’re still open", (_, 1) => "It lost", _ => "They lost" })) } }
        @if s.profit { li { p { "What your list calls a payout is only what you won, so we added what you put in." } } }
        @if !p.list.cols.is_empty() && p.by.is_empty() { li.full { details open[bad * 2 > p.list.rows.len()] { summary { "How we read your columns" } form.stack data-do="/api/notebook/bring/columns" data-body=(json!({ "pile": p.id })) {
            div.columns { @for (i, k) in p.list.cols.iter().enumerate() { @let some: Vec<&str> = p.list.rows.iter().filter_map(|r| r.1.get(i)).map(|x| x.trim()).filter(|x| !x.is_empty()).take(2).collect();
                @if !some.is_empty() { label { span { (p.list.head.get(i).filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| format!("Column {}", i + 1))) br; span.sm.mut { (bring::line(&some.join(", "), 36)) } } select data-j={ "c" (i) } { @for (v, name) in KINDS { option value=(word(v)) selected[v == *k || *k == Kind::Plain && v == Kind::Skip || *k == Kind::Got && v == Kind::Back] { (name) } } } } } } }
            div { button.btn.small type="submit" { "Read it again" } } } } } }
    }
}
#[derive(Deserialize, Default)]
struct Ask { #[serde(default)] page: usize, #[serde(default)] fix: String }
async fn check(State(e): St, h: HeaderMap, Query(q): Query<Ask>) -> Response {
    if !e.known(&h) { return stranger() }
    let (piles, l, styles) = seen(&e);
    if l.is_empty() { return shell("Your bets", "notebook", 0, html! { div.stack.wide { div { h1 { "Bring your bets" } p { "Nothing is waiting right now." } } (door(true)) p { a href="/notebook" { "Back to your notebook" } } } }) }
    let of = |f: &dyn Fn(&Is) -> bool| l.iter().filter(|x| f(&x.is)).collect::<Vec<_>>();
    let (new, bad, twice, old, out) = (of(&|x| matches!(x, Is::New | Is::Ends(_))), of(&|x| *x == Is::Bad), of(&|x| matches!(x, Is::Twice(_) | Is::Like(_))), of(&|x| *x == Is::Old), of(&|x| *x == Is::Out));
    let part = l.iter().filter(|x| x.is == Is::Part).count();
    let (pages, more) = (new.len().div_ceil(SHOWN).max(1), piles.iter().map(|p| p.list.more).sum::<usize>());
    let at = q.page.clamp(1, pages);
    let open = q.fix.split_once('-').and_then(|(p, i)| Some((p.parse::<i64>().ok()?, i.parse::<usize>().ok()?))).and_then(|(p, i)| Some((piles.iter().find(|x| x.id == p)?, l.iter().find(|x| x.pile == p && x.i == i)?)));
    let rows = |title: Html, l: &[&Seen], act: &dyn Fn(&Seen) -> Html| html! { section.stack { (title) ul.list.rough { @for x in l.iter().take(SHOWN) { li { div { p.sm.mut { (from(x)) } p.raw { (x.raw) } @match (&x.row, &x.is) { (Err(why), _) => p.down { (why) }, (_, Is::Twice(n)) => p { "The same bet as line " (n) "." }, (_, Is::Like(d)) => p { "It looks like one you have" @match d { Some(_) => { ", from " (date(*d)) }, None => ", without a date" } "." }, _ => {} } } div.row { (act(x)) } } } } @if l.len() > SHOWN { p.sm.mut { "And " (count((l.len() - SHOWN) as f64)) " more like these." } } } };
    let ask: String = piles.iter().zip(&styles).map(|(p, s)| questions(p, s, bad.iter().filter(|x| x.pile == p.id).count()).into_string()).collect();
    shell("Is this right?", "notebook", 0, html! { (style()) div.stack.wide {
        div.till-top { div { h1 { "Is this right?" } p { @if new.is_empty() { "There’s nothing new to write down yet. " } @else { (some(new.len(), "bet is", "bets are")) " ready. " } @if !bad.is_empty() { (some(bad.len(), "row needs", "rows need")) " your help. " } @if !old.is_empty() { (some(old.len(), "is", "are")) " in your notebook already. " } @if !out.is_empty() { (count(out.len() as f64)) " left out. " } @if part > 0 { (some(part, "row is", "rows are")) " about money that came back or moved, and not a new bet. " } "Nothing is written down until you say so." } @if more > 0 { p.down { "Your list has " (count(more as f64)) " more rows than we take at once. Bring those after these." } } }
            div.row { @if !new.is_empty() { button.btn.go type="button" data-do="/api/notebook/bring/save" { "Write " (if new.len() == 1 { "it".into() } else { some(new.len(), "bet", "bets") }) " down" } } button.btn type="button" data-do="/api/notebook/bring/drop" data-ask="Throw these rows away? What’s in your notebook stays." { "Throw them away" } } }
        @if let Some((p, x)) = open { (form(p, x)) }
        @if !ask.trim().is_empty() { ul.queries { (Html::from_already_escaped(ask)) } }
        @if !bad.is_empty() { (rows(html! { div.split { div { h2 { "We couldn’t read " (if bad.len() == 1 { "this one".into() } else { format!("these {}", count(bad.len() as f64)) }) } p { (if bad.len() == 1 { "Fix it or leave it out." } else { "Fix them or leave them out." }) " We don’t guess about money." } } @if bad.len() > 2 { button.btn.small type="button" data-do="/api/notebook/bring/rest" { "Leave all " (count(bad.len() as f64)) " out" } } } }, &bad, &|x| html! { (fixer(x)) (button("leave", x, "Leave it out")) })) }
        @if !twice.is_empty() { (rows(html! { div { h2 { "The same bet twice?" } p { "We only count one of each." } } }, &twice, &|x| html! { (button("keep", x, "It’s another bet")) })) }
        @if !new.is_empty() { section.stack { h2 { "Ready for your notebook" } table.ledger { thead { tr { @for x in ["Day", "Bet", "Price", "You put in", "How it ended", "Won or lost"] { th scope="col" { (x) } } th { span.sr { "Change it" } } } }
            tbody { @for x in new.iter().skip((at - 1) * SHOWN).take(SHOWN) { @if let Ok(r) = &x.row { tr { td.l-day { (date(r.day)) } th scope="row" { (r.name()) @if !r.game.is_empty() && r.game != r.name() { span.sm.mut { (r.game) } } span.sm.mut.small-only { (date(r.day)) " · " (short(r)) " · " (money(r.cost)) " · " (how(r)) } @if let Is::Ends(_) = x.is { span.sm.mut { "In your notebook as open. This says how it ended." } } @if !x.by.is_empty() { span.sm.mut { "Handed over by " (x.by) } } }
                td.l-odds { (odds(r)) } td.l-cost { (money(r.cost)) @if let Some(f) = r.fee.filter(|f| *f > 0.004) { span.sm.mut { (money(f)) " of it a fee" } } } td.l-end { (how(r)) @if r.live == Some(true) { span.sm.mut { "bought during the game" } } } td.l-made { @match r.made() { Some(m) => b { (gain(m)) }, None => span.mut { "Not yet" } } } td.l-act { (fixer(x)) (button("leave", x, "Leave it out")) } } } } } }
            @if pages > 1 { p.row.pages { @if at > 1 { a.btn.small href={ (CHECK) "?page=" (at - 1) } { "Before" } } span.sm { "Page " (at) " of " (pages) } @if at < pages { a.btn.small href={ (CHECK) "?page=" (at + 1) } { "Next" } } } } } }
        @if !out.is_empty() { details { summary { "Left out: " (count(out.len() as f64)) } (rows(html! {}, &out, &|x| button("leave", x, "Put it back"))) } }
    } })
}

/* ---------- the answer ---------- */
fn luck(a: &Answer) -> &'static str { scores::words(&a.v).0 }
/// 100 coins, and the gold ones did as well as they did. Or 50, one for each game it takes, and the gold ones are over.
fn coins(n: usize, of: usize, label: &str) -> Html { html! { svg.coins viewBox={ "0 0 200 " (of * 2) } role="img" aria-label=(label) { @for i in 0..of { circle.on[i < n] cx=(10 + i % 10 * 20) cy=(10 + i / 10 * 20) r="7.5" {} } } } }
fn over(a: &Answer) -> String { let g = a.v.games; format!("{} on {}", some(a.bets, "bet", "bets"), some(g, "game", "games")) }
async fn answer(State(e): St, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let (a, open) = e.notes.answer();
    let still = html! { @if open > 0 { p.sm.mut { (some(open, "bet is", "bets are")) " still open, and count" (if open == 1 { "s" } else { "" }) " once " (if open == 1 { "it’s" } else { "they’re" }) " over." } } };
    if a.bets == 0 { return shell("Good, or lucky?", "notebook", 0, html! { div.stack.wide { div { h1 { "Were you good, or lucky?" } p { "Bring your bets, and we’ll tell you what they say." } (still) } (door(true)) (pictures()) } }) }
    let (early, need) = (a.early(), ENOUGH.saturating_sub(a.v.games));
    shell("Good, or lucky?", "notebook", 0, html! { (style()) div.stack.wide {
        div.till-top { h1 { "Were you good, or lucky?" } span.cash.noted { "Real money, as written down" } }
        section.verdict { div.stack { p.big { (luck(&a)) }
            @if early { p.lead { "It takes " (ENOUGH) " finished games before skill and luck look different. You have " (a.v.games) ", so " (some(need, "more game", "more games")) " to go." } }
            @else { p.lead { (scores::words(&a.v).1) } @if a.v.word == Word::Behind { p { @if a.bad >= 0.05 { "Bad luck alone could do this: it goes this badly " (often(a.bad)) "." } @else { "Bad luck alone rarely does this: it goes this badly " (often(a.bad)) "." } } } @if a.v.word == Word::More { p { "That’s about what already happened. It doesn’t say the next ones will go the same way." } } }
            p { "It only knows the bets you brought. Leave out the losers, and it’s wrong." } }
            @if early { figure { (coins(a.v.games, ENOUGH, &format!("{} of {ENOUGH} games", a.v.games))) figcaption.sm { "One for each game it takes. The gold ones are over." } } } @else { figure { (coins(a.coins(), 100, &format!("{} of 100 coins did as well", a.coins()))) figcaption.sm { "Each coin made the same bets. The gold ones did as well as you." } } } }
        dl.facts { div { dt { "won or lost" } dd { (gain(a.made)) } } div { dt { "put in" } dd { (money(a.spent)) } } div { dt { (if a.bets == 1 { "bet" } else { "bets" }) " finished, on " (some(a.v.games, "game", "games")) } dd { (count(a.bets as f64)) } } @if a.said > 0 { div { dt { "in fees" @if a.said < a.bets { ", on the " (some(a.said, "bet that says", "bets that say")) " it" } } dd { (money(a.fees)) } } } }
        @if a.said > 0 && a.made < -0.004 && a.made + a.fees > 0.004 { p.lead { "Before fees you were up " (money(a.made + a.fees)) ". The fees took all of it." } }
        @else if a.said == 0 { p.sm.mut { "Your list doesn’t say what you paid in fees. If they weren’t in the prices, you did worse than this says." } }
        @if a.hard { p.soft { "If it stops being fun, call or text " a.nb href="tel:18006973738" { "1-800-MY-RESET" } ", day or night. It’s free and confidential." } }
        @if !early && !(a.parts.is_empty() && a.few.is_empty()) { section.stack { h2 { "Where it came from" }
            @if !a.parts.is_empty() { table.board.parts { thead { tr { @for x in ["", "Won or lost", "Bets", "Skill or luck?"] { th scope="col" { (x) } } } } tbody { @for p in &a.parts { @let w = scores::words(&p.v); tr { th scope="row" { (p.name) } td data-l="Won or lost" { b.mid { (gain(p.made)) } } td data-l="Bets" { (count(p.bets as f64)) br; span.sm.mut { "on " (some(p.v.games, "game", "games")) } } td.luck data-l="Skill or luck?" { b { (w.0) } br; span.sm.mut { (w.1) } } } } } }
                @if a.parts.len() > 1 { p.sm.mut { "Look at " (a.parts.len()) " parts, and one of them looks good by luck more easily. So each has to be further from a coin than all of it together." } } }
            @if !a.few.is_empty() { p { b { "Not enough yet. " } (a.few.iter().map(|(n, g)| format!("{}: {}", n.split(',').next().unwrap_or(n), some(*g, "more game", "more games"))).collect::<Vec<_>>().join(". ")) "." } } } }
        div.stack { div.row { a.btn.go href="/notebook/picture" { "Make a picture of it" } a.btn href="/notebook#bring" { "Bring more bets" } } (still)
            details { summary { "How this is counted" } div.stack style="margin-top:10px" { p { "The price you paid, with the fee in it, is the chance your bet had. A bet at 60¢ wins 60 times in 100 when nobody is better than the price. We play your bets 4,000 times with those chances, and count how often chance alone does as well as you." } p { "Bets on the same game are one game, because they win and lose together. When a list has no name for the game, the same team on the same day is the same game." @if a.undated > 0 { " " (some(a.undated, "bet has", "bets have")) " no day, so everything on one team counts as one game there." } @if a.nameless > 0 { " " (some(a.nameless, "bet doesn’t", "bets don’t")) " say who played, and those from one day count as one game." } } } } }
    } })
}

/* ---------- a picture to send ---------- */
/// What's on it. Dollars only when they turn them on.
fn picture(a: &Answer, money_on: bool, me: Value) -> Value {
    let (early, w) = (a.early(), luck(a));
    let line = if early { format!("{} of the {ENOUGH} games it takes.", a.v.games) } else if a.v.luck < 0.0095 { format!("A coin does as well {}.", often(a.v.luck)) } else { format!("A coin does as well {} times in 100.", a.coins()) };
    let made = if !money_on { String::new() } else { format!("{}{}", if a.made > 0.004 { "+" } else { "" }, money(a.made)) };
    json!({ "app": NAME, "name": "good-or-lucky", "head": "Was I good, or lucky?", "word": w, "line": line, "coins": if early { a.v.games } else { a.coins() }, "of": if early { ENOUGH } else { 100 }, "bets": over(a), "made": made, "up": a.made >= 0.0, "me": me, "foot": "Real bets, counted on my own computer." })
}
#[derive(Deserialize, Default)]
struct Show { #[serde(default)] money: String }
async fn show(State(e): St, h: HeaderMap, Query(q): Query<Show>) -> Response {
    if !e.known(&h) { return stranger() }
    let (a, _) = e.notes.answer();
    if a.bets == 0 { return shell("Something to show", "notebook", 0, html! { div.stack { h1 { "Something to show" } p { "There’s nothing to draw until you bring some bets." } p { a href="/notebook" { "Open your notebook" } } } }) }
    let on = q.money == "on";
    let p = picture(&a, on, portrait("you", &e.watch()).json());
    let text = |k: &str| p[k].as_str().unwrap_or("").to_string();
    let words = format!("Was I good, or lucky? {}. {} {}.", text("word"), text("line"), over(&a));
    shell("Something to show", "notebook", 0, html! { div.stack.wide {
        div.till-top { div { h1 { "Something to show" } p { "Drawn on your computer. Nobody sees it until you send it." } } div.tabs { a href="/notebook/picture" aria-current=[(!on).then_some("true")] { "Without dollars" } a href="/notebook/picture?money=on" aria-current=[on.then_some("true")] { "With dollars" } } }
        div.show { canvas #picture width="1080" height="1350" data-verdict=(p) role="img" aria-label=(format!("{words} {}", text("made"))) {}
            div.stack { p.mid { "“" (words) "”" } div.row { button.btn.go type="button" data-picture-save { "Save the picture" } button.btn type="button" data-picture-copy { "Copy it" } button.btn type="button" data-copy=(words) { "Copy the words" } } p { a href="/notebook/luck" { "Back to the answer" } } } }
    } })
}
pub fn routes() -> Router<App> {
    Router::new().route("/notebook/check", get(check)).route("/notebook/luck", get(answer)).route("/notebook/picture", get(show)).route("/api/notebook/bring", post(take).layer(DefaultBodyLimit::max(bring::SIZE + 1024)))
        .route("/api/notebook/bring/leave", post(leave)).route("/api/notebook/bring/rest", post(rest)).route("/api/notebook/bring/keep", post(keep)).route("/api/notebook/bring/fix", post(fix)).route("/api/notebook/bring/about", post(about)).route("/api/notebook/bring/columns", post(columns)).route("/api/notebook/bring/save", post(save)).route("/api/notebook/bring/drop", post(drop_it))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// December 26, 2026.
    const TODAY: i64 = 20_813;
    fn pile(t: &str) -> Pile { Pile { id: 1, list: bring::open(t.as_bytes()).unwrap(), ..Pile::default() } }
    fn is(l: &[Pile], known: &[(String, String, String, bool)]) -> Vec<Is> { look(l, known, TODAY).0.into_iter().map(|x| x.is).collect() }
    /// What the notebook would know after a yes to all of it.
    fn after(l: &[Pile]) -> Vec<(String, String, String, bool)> { look(l, &[], TODAY).0.into_iter().filter(|x| x.is != Is::Part).enumerate().filter_map(|(i, x)| { let r = x.row.ok()?; Some((format!("n{i}"), r.key(), r.id.clone(), r.end == End::Open)) }).collect() }
    #[test]
    fn the_same_bet_counts_once() {
        let l = [pile("12/3 Lakers -150 $50 W\n12/3 Lakers -150 $50 W\n12/4 Lakers -150 $50 W\n12/5 Bills $5 W")];
        assert_eq!(is(&l, &[]), [Is::New, Is::Twice(1), Is::New, Is::Bad]);
        // They say it's another one, and then the notebook has two of it, whoever brings them again.
        let mut two = l.clone();
        two[0].keep.insert(1);
        assert_eq!(is(&two, &[]), [Is::New, Is::New, Is::New, Is::Bad]);
        assert_eq!(is(&l, &after(&two)), [Is::Old, Is::Old, Is::Old, Is::Bad]);
        // The same bet from another place, in another shape.
        assert_eq!(is(&[pile("Date,Bet,Odds,Stake,Result\n2026-12-03,Lakers,-150,50.00,Win\n")], &after(&l)), [Is::Old]);
        // It was open, and this list knows how it ended.
        assert_eq!(is(&[pile("12/3 Lakers -150 $50 W")], &after(&[pile("12/3 Lakers -150 $50")])), [Is::Ends("n0".into())]);
        // A day apart, or without a day, it could be the same one, and then they say. In one list, two days are two bets.
        let lakers = after(&[pile("12/3 Lakers -150 $50 W")]);
        assert_eq!(is(&[pile("12/4 Lakers ML 60¢ $50 W\n12/5 Lakers -150 $50 W\nLakers -150 $50 W")], &lakers), [Is::Like(Some(20_790)), Is::New, Is::Like(Some(20_790))]);
        assert_eq!(is(&[pile("12/3 Lakers -150 $50 W\n12/4 Lakers -150 $50 W")], &[]), [Is::New, Is::New]);
        assert_eq!(is(&[pile("12/3 Lakers -150 $50 W\n12/4 Lakers -150 $50 W")], &lakers), [Is::Old, Is::New]);
        assert_eq!(is(&[pile("12/3 Lakers -150 $50 W"), Pile { id: 2, by: "Claude".into(), ..pile("12/4 Lakers -150 $50 W") }], &[]), [Is::New, Is::Like(Some(20_790))]);
        // Two bets with names of their own aren't the same one, however alike they are.
        let t = "Bet ID,Date,Bet,Odds,Stake,Result\nabc-1001,12/3/2026,Lakers,-150,50,W\nabc-1002,12/3/2026,Lakers,-150,50,W\n";
        assert_eq!((is(&[pile(t)], &[]), is(&[pile(t)], &after(&[pile(t)]))), (vec![Is::New, Is::New], vec![Is::Old, Is::Old]));
    }
    #[test]
    fn what_came_back_isnt_another_bet() {
        let t = "Market,Action,Amount,Shares,Outcome,Date,Hash\nHornets vs Magic,Buy,41,100,Hornets,12/23/2026,0xaa01\nHeat vs Bulls,Buy,30,60,Bulls,12/22/2026,0xaa02\n,Deposit,50,,,12/1/2026,0xaa03\n";
        let (l, more) = ([pile(t)], [pile(&format!("{t}Hornets vs Magic,Redeem,100,100,,12/24/2026,0xaa04\n"))]);
        assert_eq!((is(&l, &[]), is(&more, &[])), (vec![Is::New, Is::New, Is::Part], vec![Is::New, Is::New, Is::Part, Is::Part]));
        // The same file a day later says how the first one ended.
        assert_eq!(is(&more, &after(&l)), [Is::Ends("n0".into()), Is::Old, Is::Part, Is::Part]);
        assert_eq!(is(&more, &after(&more)), [Is::Old, Is::Old, Is::Part, Is::Part]);
    }
    #[test]
    fn a_row_they_wrote_again_takes_the_place_of_the_old_one() {
        let mut p = pile("12/3 Lakers $50 W\n12/4 Celtics -110 $11 W");
        assert_eq!(is(&[p.clone()], &[]), [Is::Bad, Is::New]);
        p.fixed.insert(0, Cells::from([(Kind::Pick, "Lakers".into()), (Kind::Price, "-150".into()), (Kind::Cost, "50".into()), (Kind::Result, "won".into()), (Kind::Day, "12/3/2026".into())]));
        assert_eq!(is(&[p.clone()], &[]), [Is::New, Is::New]);
        p.out.insert(1);
        p.done.insert(0);
        assert_eq!(is(&[p], &[]), [Is::Out]);
        // What's on disk comes back as it was.
        let mut p = pile("a\tb\tc\n1\t2\t3");
        p.fixed.insert(0, Cells::from([(Kind::Pick, "Lakers".into())]));
        let t = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::to_string(&serde_json::from_str::<Pile>(&t).unwrap()).unwrap(), t);
    }
    #[test]
    fn the_picture_has_no_dollars_unless_they_ask() {
        use crate::{honest::{self, Bet}, results::{Past, Tale}};
        let bets = |n: usize| (0..n).map(|i| Bet { past: Past { cat: String::new(), event: format!("g{i}"), slug: String::new(), title: String::new(), pick: String::new(), at: 0, end: 1, paid: Some(1.0), tale: Tale { shares: 100.0, spent: 50.0, back: if i % 2 == 0 { 100.0 } else { 0.0 }, ..Tale::default() } }, day: None, sport: String::new(), live: None, fee: false, named: true }).collect::<Vec<_>>();
        let a = honest::answer(&bets(61));
        let p = picture(&a, false, json!({}));
        assert!(!p.to_string().contains('$') && p["word"] == "Could be luck" && p["bets"] == "61 bets on 61 games" && p["of"] == 100, "{p}");
        assert_eq!(picture(&a, true, json!({}))["made"], "+$50");
        let p = picture(&honest::answer(&bets(20)), false, json!({}));
        assert!(p["word"] == "Too early to say" && p["coins"] == 20 && p["of"] == ENOUGH && p["line"] == "20 of the 50 games it takes.", "{p}");
    }
    /// Rows wait, get read and get written down. There's no road from here to an order, and an agent only adds to what waits.
    #[test]
    fn nothing_here_can_bet_and_agents_only_hand_over() {
        let code = include_str!("brought.rs").split("#[cfg(test)]").next().unwrap();
        for word in ["polymarket::", "vault", "try_out", "begin(", "Order", "house", "reqwest", "Idea", "practice::"] { assert!(!code.contains(word), "brought.rs mentions {word}") }
        let tool = code.split("pub fn tool(").nth(1).unwrap().split("\n}").next().unwrap();
        assert!(tool.matches("notes.").count() == 1 && tool.contains("notes.desk.change(") && !tool.contains("notes.bring"));
        for f in [include_str!("bring.rs"), include_str!("same.rs"), include_str!("honest.rs")] { for word in ["reqwest", "time::now", "std::fs", "tokio"] { assert!(!f.split("#[cfg(test)]").next().unwrap().contains(word), "{word}") } }
    }
}
