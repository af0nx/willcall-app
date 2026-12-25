//! The scoreboard and the results of each practice account: what every bet did, what the agent said about it, and how much of it luck could explain.
use crate::{market::lock, office::App, orders::{Bet, Limits, Real, cents, count, money}, pages::{gain, oops, shell, stamp, stranger}, place, players, practice::START, start::{Beat, beat, told as against}, results::{ENOUGH, Past, Said, Tale, Verdict, Word, often, random, verdict}, time, tonight::{idle, portrait}};
use axum::{Router, extract::{Path, State}, http::{HeaderMap, header}, response::{IntoResponse, Response}, routing::get};
use maud::{Html, html};
use std::sync::Arc;

/* ---------- the numbers ---------- */
struct Score { acc: Real, worth: f64, v: Verdict, /* against the price when games started, and among how many accounts */ b: Beat, tries: usize }
/// `tries`: how many accounts are being compared.
fn score(e: &App, acc: Real, tries: usize) -> Score {
    let h = &acc.history;
    let key = (h.n, h.past.last().map_or(0, |p| p.end));
    // Chance only plays again when another bet ends.
    let dice = { let mut d = lock(&e.dice); if d.0 != key || d.1.0.is_empty() { *d = (key, Arc::new((random(&h.past), beat(&h.past)))) } d.1.clone() };
    let down = acc.bets.iter().map(|b| b.cost - acc.price(&b.to.slug, b.to.long).map_or(b.cost, |p| p * b.shares)).sum();
    let v = verdict(&h.past, &dice.0, down, tries);
    Score { worth: acc.worth().unwrap_or(START), v, acc, b: dice.1.clone(), tries }
}
/// Every account that finished a bet, and every one that was started over or removed after it did.
fn tries(e: &App, own: &Real) -> usize { let l = lock(&e.players); (own.history.n > 0) as usize + l.seats.iter().filter(|x| x.1.see().history.n > 0).count() + l.again }
/// The person's own practice, to put next to their real bets.
pub fn own(e: &App) -> (Verdict, Beat) { let a = e.see(); let n = tries(e, &a); let s = score(e, a, n); (s.v, s.b) }
/// In a few words, and why.
pub fn words(v: &Verdict) -> (&'static str, String) {
    let same = format!("Picking at random at the same prices does this well {}.", often(v.luck));
    match v.word { Word::Early => ("Too early to say", format!("{} of the {ENOUGH} finished games it takes.", v.games)), Word::Behind => ("Behind so far", same), Word::Luck => ("Could be luck", same), Word::More => ("More than luck, so far", same) }
}
fn paid(t: &Tale) -> String { match (t.line > 0.005, t.line < t.shares - 0.005) { (true, false) => "waited in line", (true, true) => "partly waited in line", _ => "bought right away" }.into() }
fn end(p: &Past) -> &'static str { match p.paid { None => "sold", Some(x) if x > 0.995 => "won", Some(x) if x < 0.005 => "lost", Some(_) => "paid part" } }
fn some(n: usize, what: &str) -> String { format!("{n} {what}{}", if n == 1 { "" } else { "s" }) }
/// What an agent reads about itself. Only its own account.
pub fn told(e: &App, n: usize) -> String {
    let s = score(e, e.see(), 1);
    let (a, h) = (&s.acc, &s.acc.history);
    let mut o = vec![format!("Practice money. Started with {}, now {}: {}{}. {} finished, in {}. Fees paid: {}. Worst fall from a high point: {}.", money(START), money(s.worth), if s.worth < START { "down " } else { "up " }, money((s.worth - START).abs()), some(h.n, "bet"), some(s.v.games, "game"), money(h.fees), money(h.fall))];
    if a.waited.asked > 0.0 { o.push(format!("Waiting in line: {} of {} shares came, and they cost {} {} than buying right away.", count(a.waited.got), count(a.waited.asked), money(a.waited.saved.abs()), if a.waited.saved < 0.0 { "more" } else { "less" })) }
    o.push(if s.v.word == Word::Early { format!("Too early to say if this is skill: it takes {ENOUGH} finished games.") } else { format!("Picking at random at the same prices does this well {}.", often(s.v.luck)) });
    if h.n > 0 { o.push(format!("Against the last price: {} {}{}", s.b.says("you"), s.b.luck(s.tries), s.b.out().map_or(String::new(), |x| format!(" {x}")))) }
    if h.past.is_empty() { o.push("No bet has finished yet. my_account shows the open ones.".into()) }
    for p in h.past.iter().rev().take(n) { o.push(format!("- {}, {} ({}): {} shares, {}, cost {}, got {} back, fees of {} included, {}{}.{}{}", time::date(p.end), p.pick, p.title, count(p.tale.shares), paid(&p.tale), money(p.tale.spent), money(p.tale.back), money(p.tale.fee), if p.tale.made() < 0.0 { "lost " } else { "made " }, money(p.tale.made().abs()), against(&p.tale, "You").map_or(String::new(), |x| format!(" {x}")), p.tale.said.iter().filter(|x| !x.why.is_empty()).map(|x| format!(" Reason to {}: “{}”", if x.sold { "sell" } else { "buy" }, x.why)).collect::<String>())) }
    o.join("\n")
}
/// Everyone side by side, for the person's own agent: the same numbers as the scoreboard page.
pub fn everyone(e: &App) -> String {
    let (own, seats) = (e.see(), lock(&e.players).seats.clone());
    let tries = tries(e, &own);
    let mut l = vec![("The customer".to_string(), score(e, own, tries))];
    l.extend(seats.iter().map(|(p, a)| (p.name.clone(), score(a, a.see(), tries))));
    l.sort_by(|a, b| b.1.worth.total_cmp(&a.1.worth));
    let mut o = vec![format!("Practice money at real prices. Everyone started with {}. The order below is only the money right now.", money(START))];
    for (i, (name, s)) in l.iter().enumerate() { let (h, (word, why)) = (&s.acc.history, words(&s.v)); o.push(format!("{}. {name}{}: {}, {}. {} finished, {} open. Worst fall: {}. {word}: {why}", i + 1, if s.acc.on { "" } else { " (paused)" }, money(s.worth), match s.worth - START { x if x.abs() < 0.005 => "even".into(), x => format!("{} {}", if x < 0.0 { "down" } else { "up" }, money(x.abs())) }, some(h.n, "bet"), s.acc.bets.len(), money(h.fall))) }
    o.push(if seats.is_empty() { "It’s only the customer so far. Under Your agents in Willcall they can add an agent, and it starts with the same money.".into() } else { format!("The more accounts are compared, the likelier it is that the best one was lucky. It takes {ENOUGH} finished games before a result says anything.") });
    o.join("\n")
}

/* ---------- a file to take away ---------- */
/// Text for a spreadsheet, that can't turn into a formula.
pub fn cell(s: &str) -> String {
    // Where a comma is for decimals, a spreadsheet starts a new cell at every semicolon, also in the middle of our quotes.
    let mut s: String = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.into() };
    if let Some((a, b)) = s.split_once(';') { s = format!("{a};{}", b.split(';').map(|x| if x.trim_start().starts_with(['=', '+', '-', '@', '"']) { format!("'{x}") } else { x.into() }).collect::<Vec<String>>().join(";")) }
    format!("\"{}\"", s.replace('"', "\"\""))
}
pub fn day(t: i64) -> String { let d = time::et(t); format!("{}-{:02}-{:02} {:02}:{:02}", d.y, d.m, d.d, d.h, d.min) }
fn csv(a: &Real) -> String {
    let mut o = String::from("\u{feff}bought (New York time),ended (New York time),market,pick,how,shares,paid with fees,of that and of selling: fees,got back,result,saved by waiting,how it ended,reason to buy,reason to sell,agent,paid a share with fees,price when the game started,no such price because it\r\n");
    let why = |t: &Tale, sold: bool| cell(&t.said.iter().filter(|x| x.sold == sold && !x.why.is_empty()).map(|x| x.why.as_str()).collect::<Vec<_>>().join(" / "));
    let by = |t: &Tale| { let mut l: Vec<&str> = t.said.iter().map(|x| x.by.as_str()).collect(); l.dedup(); cell(&l.join(", ")) };
    let kick = |t: &Tale, open: bool| format!("{:.4},{},{}", if t.shares > 0.0 { t.spent / t.shares } else { 0.0 }, t.kick.price().filter(|_| !open).map_or(String::new(), |p| format!("{p:.4}")), cell(if open { "" } else { t.kick.why().map_or("", |g| g.why()) }));
    let mut row = |at: i64, ended: String, title: &str, pick: &str, t: &Tale, made: String, how: &str| o += &format!("{},{ended},{},{},{},{:.2},{:.2},{:.2},{:.2},{made},{:.2},{how},{},{},{},{}\r\n", day(at), cell(title), cell(pick), paid(t), t.shares, t.spent, t.fee, t.back, t.saved, why(t, false), why(t, true), by(t), kick(t, how == "still open"));
    for p in &a.history.past { row(p.at, day(p.end), &p.title, &p.pick, &p.tale, format!("{:.2}", p.tale.made()), end(p)) }
    for b in &a.bets { row(b.at, String::new(), &b.to.title, &b.to.pick, &b.tale, String::new(), "still open") }
    o
}

/* ---------- pages ---------- */
/// Money over time. The thin line across is what they started with.
fn chart(l: &[(i64, f64)], big: bool) -> Html {
    let (Some(a), Some(z)) = (l.first(), l.last()) else { return html! {} };
    let (lo, hi) = l.iter().fold((START, START), |m, x| (m.0.min(x.1), m.1.max(x.1)));
    // A few dollars up or down shouldn't look like a mountain.
    let pad = ((200.0 - (hi - lo)) / 2.0).max((hi - lo) * 0.08);
    let (lo, hi) = (lo - pad, hi + pad);
    let at = |t: i64, x: f64| (1000.0 * (t - a.0) as f64 / (z.0 - a.0).max(1) as f64, 100.0 * (hi - x) / (hi - lo));
    let points: Vec<(f64, f64)> = l.iter().map(|p| at(p.0, p.1)).collect();
    let path = points.iter().enumerate().map(|(i, p)| format!("{}{:.1} {:.2}", if i == 0 { "M" } else { "L" }, p.0, p.1)).collect::<String>();
    let base = at(a.0, START).1;
    let svg = html! { svg viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true" { path.base d=(format!("M0 {base:.2}H1000")) {} path.line d=(path) {} @if big { path.cross d="M0 0V100" {} } } };
    if !big { return html! { div.spark { (svg) } } }
    let data = serde_json::to_string(&l.iter().zip(&points).map(|(p, x)| ((x.0 * 10.0).round() / 10000.0, format!("{} on {}, {}", money(p.1), time::date(p.0), time::clock(p.0)))).collect::<Vec<_>>()).unwrap_or_default();
    html! { figure.money data-money=(data) role="img" aria-label=(format!("From {} on {} to {} on {}", money(a.1), time::date(a.0), money(z.1), time::date(z.0))) {
        div.plot { (svg) span.start style=(format!("top:{base:.1}%")) { (money(START)) " to start" } }
        figcaption.split { span { (time::date(a.0)) } span.read { (money(z.1)) " now" } span { (time::date(z.0)) } }
    } }
}
/// What the table has a column for. One where nobody has anything yet is left out.
struct Has { fees: bool, waited: bool, beat: bool, fall: bool }
fn row(name: &str, id: &str, s: &Score, own: bool, has: &Has) -> Html {
    let (h, (word, why)) = (&s.acc.history, words(&s.v));
    let w = s.acc.waited;
    html! { tr {
        th scope="row" { div.side { (portrait(id, &s.acc).svg("")) div { a href={ "/results/" (id) } { (name) } @if !s.acc.on { span.sm.mut { (if own { " betting is off" } else { " paused" }) } } } } (chart(&h.money, false)) }
        td data-l="Money now" { b.mid { (money(s.worth)) } br; (gain(s.worth - START)) }
        td data-l="Bets finished" { (h.n) @if !s.acc.bets.is_empty() { span.sm.mut { br; (s.acc.bets.len()) " open" } } }
        @if has.fees { td data-l="Paid in fees" { (money(h.fees)) } }
        @if has.waited { td data-l="Saved by waiting" { @if w.asked > 0.0 { (gain(w.saved)) } @else { span.mut { "Hasn’t waited" } } } }
        @if has.beat { td data-l="Against the last price" { @if s.b.games > 0 { (points(&s.b)) br; span.sm.mut { (some(s.b.games, "game")) } } @else { span.mut { "Nothing yet" } } } }
        @if has.fall { td data-l="Worst fall" { (money(h.fall)) } }
        td.luck data-l="Skill or luck?" { b { (word) } br; span.sm.mut { (why) } }
    } }
}
async fn board(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let own = e.watch();
    let tries = tries(&e, &own);
    let seats = lock(&e.players).seats.clone();
    let mut l = vec![("You".to_string(), "you".to_string(), score(&e, own, tries))];
    l.extend(seats.iter().map(|(p, a)| (p.name.clone(), p.id.clone(), score(a, a.watch(), tries))));
    l.sort_by(|a, b| idle(&a.2.acc).cmp(&idle(&b.2.acc)).then(b.2.worth.total_cmp(&a.2.worth)));
    let any = |f: &dyn Fn(&Score) -> bool| l.iter().any(|x| f(&x.2));
    let has = Has { fees: any(&|s| s.acc.history.fees > 0.0), waited: any(&|s| s.acc.waited.asked > 0.0), beat: any(&|s| s.b.games > 0), fall: any(&|s| s.acc.history.n > 0) };
    let good: Vec<&str> = l.iter().filter(|x| x.2.v.word == Word::More).map(|x| x.0.as_str()).collect();
    let gone = lock(&e.players).again;
    shell("Scoreboard", "scores", 5, html! { div.stack.wide {
        div.till-top { div { h1 { "Scoreboard" } p { @if seats.is_empty() { "It’s only you so far. Add an agent and it starts with the same $10,000." }
            @else if l.iter().all(|x| x.2.v.word == Word::Early) { "No winner yet. It takes " (ENOUGH) " finished games before the order says anything." }
            @else if good.is_empty() { "No winner. Luck can explain everyone who’s ahead." }
            @else { (good.join(" and ")) (if good.len() == 1 && good[0] != "You" { " is" } else { " are" }) " doing better than luck easily explains, so far." } } }
            @if !seats.is_empty() && has.fall { a.btn href="/week?of=agents" { "Make a picture of it" } } }
        table.board { thead { tr { @for (x, on) in [("", true), ("Money now", true), ("Bets finished", true), ("Paid in fees", has.fees), ("Saved by waiting", has.waited), ("Against the last price", has.beat), ("Worst fall", has.fall), ("Skill or luck?", true)] { @if on { th scope="col" { (x) } } } } } tbody { @for (name, id, s) in &l { (row(name, id, s, id == "you", &has)) } } }
        (players::invite(&e, false))
        details.fold #luck { summary { "How we tell skill from luck" } div.stack {
            p { "We play each account’s finished bets again 4,000 times at the same prices, and let chance decide every game. If many of those do as well, luck explains the result." }
            p { "All bets on one game count as one, and open bets that are losing count against you. The more accounts you compare, the likelier it is that the best one was lucky, so we ask for more proof."
                @if tries > 1 { " You’ve tried " (tries) (if gone > 0 { ", counting the ones you removed or started over." } else { "." }) } }
            p.sm.mut { "Doing well here doesn’t mean doing well with real money." } } }
    } })
}
/// 1.2¢ better, in color.
pub fn points(b: &Beat) -> Html { let x = (b.by * 1000.0).round() / 1000.0; html! { span.up[x > 0.0].down[x < 0.0] { @if x == 0.0 { "The same" } @else { (cents(x.abs())) (if x > 0.0 { " better" } else { " worse" }) } } } }
/// Did they buy better than the last price? `who`: you or it.
pub fn bought(b: &Beat, tries: usize, who: &str) -> Html { html! { section.stack #start { h2 { "Against the last price" }
    @if b.games > 0 { p { (b.says(who)) } p { (b.luck(tries)) } } @else { p { "Buying for less than the price when the game starts is an early sign of good picks. " (b.says(who)) } }
    @if let Some(x) = b.out() { p.sm.mut { (x) } }
    @if b.games > 0 { p.sm.mut { "Buying under the last price is a good sign, and no promise of profit: that price can be wrong too." } } } } }
/// One account by its name in an address, and what to call it.
fn find(e: &App, id: &str) -> Option<(String, App)> { if id == "you" { return Some(("You".into(), e.clone())) } let (p, a) = lock(&e.players).find(id)?; Some((p.name, a)) }
fn quote(s: &Said) -> Html { html! { p.sm { @if s.why.is_empty() { span.mut { (s.by) " gave no reason to " (if s.sold { "sell" } else { "buy" }) "." } } @else { "“" (s.why) "” " span.mut { (s.by) @if s.sold { ", when selling" } } } } } }
fn ended(p: &Past, now: i64, who: &str) -> Html {
    let t = &p.tale;
    html! { li.stack.tight { div.split { div { b { (p.pick) } " " span.mut.sm { (p.title) } } b.nb { (gain(t.made())) } }
        p.sm.mut { (stamp(p.end, now)) ": " (end(p)) ". " (count(t.shares)) " shares, " (paid(t)) " for " (money(t.spent)) @if t.fee > 0.004 { ", with " (money(t.fee)) " in fees" } ". " (money(t.back)) " came back." }
        @if let Some(x) = against(t, who) { p.sm { (x) } }
        @for s in &t.said { (quote(s)) } } }
}
fn open(b: &Bet, a: &Real) -> Html { html! { li.stack.tight { div.split { div { b { (b.to.pick) } " " span.mut.sm { (b.to.title) } } @if let Some(p) = a.price(&b.to.slug, b.to.long) { span.nb { "worth about " b { (money(p * b.shares)) } } } }
    p.sm.mut { (count(b.shares)) " shares, " (paid(&b.tale)) " for " (money(b.cost)) "." } @for s in &b.tale.said { (quote(s)) } } } }
async fn mine(s: State<App>, h: HeaderMap) -> Response { results(s, h, Path("you".into())).await }
async fn results(State(e): State<App>, h: HeaderMap, Path(id): Path<String>) -> Response {
    if !e.known(&h) { return stranger() }
    let Some((name, x)) = find(&e, &id) else { return oops("That account isn’t here anymore", "It was removed, and its results with it.") };
    let (own, now) = (id == "you", time::now());
    let s = score(&x, x.watch(), tries(&e, &e.see()));
    let (a, h, (word, why)) = (&s.acc, &s.acc.history, words(&s.v));
    let (w, line) = (a.waited, a.active().collect::<Vec<_>>());
    // Fees of buying right away, on finished and open bets alike.
    let now_shares: f64 = h.past.iter().map(|p| &p.tale).chain(a.bets.iter().map(|b| &b.tale)).map(|t| t.shares - t.line).sum();
    // Someone who never bet gets no zeros to read.
    let empty = idle(a) && w.asked < 0.005;
    shell(&if own { "Your results".into() } else { format!("{name}, results") }, "scores", 5, html! { div.stack.wide {
        div.till-top { div.side { (portrait(&id, a).svg("big")) div { h1 { (if own { "Your results" } else { &name }) } p { "Made-up money, real prices. " @if !a.on { (if own { "Betting is off." } else { "This agent is paused." }) } } } }
            div.row { @if own && h.n > 0 { a.btn href="/week" { "Your week as a picture" } } @if !empty { a.btn href={ "/results/" (id) "/csv" } download { "Download as CSV" } } @if !own { a.btn href={ "/agents/" (id) } { "Connect or change" } } } }
        @if empty { div.blank.big { p { "None yet. A bet lands here when its game ends, or when it’s sold." } } } @else {
        dl.facts { div { dt { "in all, " (if s.worth < START { "down " } else { "up " }) (money((s.worth - START).abs())) } dd { (money(s.worth)) } } div { dt { (if h.n == 1 { "bet finished" } else { "bets finished" }) } dd { (h.n) } } div { dt { "paid in fees" } dd { (money(h.fees)) } } div { dt { "worst fall from a high point" } dd { (money(h.fall)) } } }
        (chart(&h.money, true))
        div.cols {
            div.stack.wide {
                section.stack { div { h2 { "Finished bets" } @if h.past.iter().any(|p| !p.tale.said.is_empty()) { p.mut { "The words in quotes are the agent’s, not ours, and not advice." } } }
                    @if h.past.is_empty() { p { "None yet. A bet lands here when its game ends or when it’s sold." } }
                    ul.list { @for p in h.past.iter().rev().take(30) { (ended(p, now, if own { "You" } else { "It" })) } }
                    @if h.past.len() > 30 { details { summary { "Older" } ul.list { @for p in h.past.iter().rev().skip(30).take(170) { (ended(p, now, if own { "You" } else { "It" })) } } } }
                    @if h.past.len() > 200 { p.sm.mut { "The older ones are in the CSV" @if h.n > h.past.len() { ", which has the last " (h.past.len()) } "." } }
                    @if let Some(t) = h.before { p.sm.mut { "Bets that ended before " (time::date(t)) " aren’t listed. That version of Willcall didn’t keep them." } } }
            }
            div.stack.wide {
                @if h.n > 0 { section.tint.stack { h2 { (word) } p { (why) } p.sm.mut { a href="/scores#luck" { "How we tell skill from luck" } } } }
                @if s.b.games > 0 || s.b.out().is_some() { (bought(&s.b, s.tries, if own { "you" } else { "it" })) }
                @if w.asked > 0.0 { section.stack { h2 { "Buying right away or waiting" }
                    @if now_shares > 0.005 { p { "Right away: " b { (money(h.fees)) } " in fees, buying and selling." } }
                    p { "Waiting: no fee. " (count(w.got)) " of " (count(w.asked)) " shares came" @if w.got > 0.0 { ", for " b { (money(w.saved.abs())) (if w.saved < 0.0 { " more" } else { " less" }) } " than buying them right away when asked" } "." } @if w.got > 0.0 && w.got < w.asked - 0.005 { p.sm.mut { "The ones that didn’t come are a cost too, and not in that number." } } } }
                @if !a.bets.is_empty() { section.stack { h2 { "Open bets" } ul.list { @for b in &a.bets { (open(b, a)) } } } }
                @if !line.is_empty() { section.stack { h2 { "In line" } ul.list { @for o in &line { li { b { (o.to.pick) } p.sm.mut { (count(o.left())) " shares at " (cents(o.part.as_ref().map_or(o.price, |p| p.send.price))) } @if !o.why.is_empty() { (quote(&Said { by: o.by.clone(), why: o.why.clone(), sold: false })) } } } } } }
                @if let Some(Limits { risk, order, day }) = a.limits.filter(|_| !own) { p.sm.mut { "Its limits: " (money(risk)) " at risk at once, " (money(order)) " on one order, " (money(day)) " lost in a day." } }
            }
        } }
    } })
}
async fn take(State(e): State<App>, h: HeaderMap, Path(id): Path<String>) -> Response {
    if !e.known(&h) { return stranger() }
    let Some((_, x)) = find(&e, &id) else { return oops("That account isn’t here anymore", "It was removed, and its results with it.") };
    // Only names we made ourselves get here, so this one is safe in a header.
    ([(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"willcall-practice-{id}.csv\""))], csv(&x.see())).into_response()
}
/// Practice only, like the accounts themselves.
pub fn routes() -> Router<App> { if place::practice() { Router::new().route("/scores", get(board)).route("/results", get(mine)).route("/results/{id}", get(results)).route("/results/{id}/csv", get(take)) } else { Router::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::Clock;
    #[test]
    fn a_reason_is_never_a_formula() {
        let mut a = Real::practice(START, Clock { now: 1_798_045_200_000, pace: 1.0 });
        let mut tale = Tale { shares: 100.0, spent: 41.67, fee: 1.67, back: 100.0, ..Tale::default() };
        tale.say("Claude", "=HYPERLINK(\"http://x\"), they’re rested", false);
        a.history.end(Past { cat: "nba".into(), event: "g".into(), slug: "s".into(), title: "Hornets at Magic".into(), pick: "Hornets".into(), at: 1_798_045_200_000, end: 1_798_056_000_000, paid: Some(1.0), tale });
        let t = csv(&a);
        assert_eq!(t.lines().nth(1).unwrap(), "2026-12-23 12:00,2026-12-23 15:00,\"Hornets at Magic\",\"Hornets\",bought right away,100.00,41.67,1.67,100.00,58.33,0.00,won,\"'=HYPERLINK(\"\"http://x\"\"), they’re rested\",\"\",\"Claude\",0.4167,,\"from before Willcall kept that price\"");
        assert_eq!((cell("a; =1+1;b;-2"), cell("x;\"=1\"")), ("\"a;' =1+1;b;'-2\"".into(), "\"x;'\"\"=1\"\"\"".to_string()));
        assert_eq!((t.lines().count(), t.lines().next().unwrap().split(',').count()), (2, 18));
    }
}
