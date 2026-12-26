//! The notebook: bets people made themselves on Polymarket's own site or app, written down here by them or by an agent they told.
//! Willcall follows the price and how it ends, and knows nothing else about them. Nothing in this file can send an order, and practice never touches it.
use crate::{agents, bring::{self, Row}, brought, exchange::FEE, honest::{self, Answer, Bet}, market::{CATS, Cat, EPS, Event, Line, View, cat, clean, lock}, office::{App, Out, Press, read, say, write}, orders::{Clock, Target, cents, count, fee, money}, pages::{self, gain, shell, stamp, stranger}, passkey::secret, place, results::{Past, Tale, Verdict, random, verdict}, same::{self, Clue}, scores::{self, cell, day}, start::{Beat, Gap, Kick, beat, told}, time, welcome};
use axum::{Json, Router, extract::{Path, Query, State}, http::{HeaderMap, header}, response::{IntoResponse, Response}, routing::{get, post}};
use maud::{Html, html};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::{BTreeSet, HashMap}, sync::{Arc, Mutex}};

const FILE: &str = "notebook.json";
/// The whole file is written again at every change, so it can't grow forever.
pub const MOST: usize = 10_000;
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Sale { shares: f64, /* after the fee */ got: f64, fee: f64, at: i64 }
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
struct End { /* what a share paid. None: they had sold all of it */ paid: Option<f64>, at: i64, /* they said so, and Polymarket didn't */ told: bool }
/// What only the list a bet came from can say about it.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Listed { /* days since 1970 */ day: Option<i64>, /* an id of ours, or a name */ sport: String, live: Option<bool>, /* it said the fee */ fee: bool, /* the price as it was written */ odds: String, /* the list's own name for the bet */ id: String }
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    id: String, #[serde(flatten)] to: Target, /* the agent that wrote it. Empty: the person did */ by: String, /* the person changed it since */ #[serde(default)] fixed: bool,
    shares: f64, /* of a share, before the fee */ price: f64, /* all of it, fee included */ cost: f64, fee: f64, /* bought by waiting in line */ line: bool, /* when it was written down */ at: i64, /* bought after the game started */ during: bool,
    #[serde(default)] kick: Kick, #[serde(default)] sales: Vec<Sale>, #[serde(default)] end: Option<End>, #[serde(default, skip_serializing_if = "Option::is_none")] list: Option<Listed>,
}
/// How many, the way they said it: shares, or dollars with the fee in them.
#[derive(Clone, Copy)]
enum Much { Shares(f64), Dollars(f64) }
fn cent(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
fn good(p: f64) -> Result<f64, String> { if (0.01 - EPS..=0.99 + EPS).contains(&p) { Ok(p) } else { Err("The price goes from 1¢ to 99¢ a share. For 41¢, write 41.".into()) } }
/// The fee of buying or selling right away, rounded like theirs.
fn right_away(rate: f64, n: f64, p: f64, line: bool) -> f64 { if line { 0.0 } else { cent(n * fee(rate, p)) } }

impl Entry {
    fn new(to: Target, by: &str, much: Much, price: f64, line: bool, during: bool, now: i64) -> Result<Entry, String> {
        let p = good(price)?;
        let each = p + if line { 0.0 } else { fee(to.rate, p) };
        let shares = cent(match much { Much::Shares(n) => n, Much::Dollars(usd) => usd / each });
        if !(0.01..=1_000_000.0).contains(&shares) { return Err("Say how many: from 0.01 to 1,000,000 shares.".into()) }
        let f = right_away(to.rate, shares, p, line);
        let cost = match much { Much::Shares(_) => cent(shares * p) + f, Much::Dollars(usd) => cent(usd) };
        Ok(Entry { id: secret()[..12].into(), to, by: by.into(), fixed: false, shares, price: p, cost, fee: f, line, at: now, during, kick: Kick::default(), sales: vec![], end: None, list: None })
    }
    /// One row of a list the person brought and said yes to. Its fee is what the list says, so nothing is added.
    fn listed(r: &Row, by: &str, now: i64) -> Entry {
        let title = if r.game.is_empty() { r.name() } else { &r.game };
        let to = Target { cat: cat(&r.sport).map_or("", |c| c.id).into(), league: String::new(), event: format!("list:{}", title.to_lowercase()), slug: String::new(), title: title.into(), pick: r.name().into(), long: true, start: 0, rate: 0.0, tick: 0.01, game: false };
        let mut x = Entry { id: secret()[..12].into(), to, by: by.into(), fixed: false, shares: r.shares, price: r.price, cost: r.cost, fee: r.fee.unwrap_or(0.0), line: false, at: now, during: r.live == Some(true), kick: Kick::default(), sales: vec![], end: None, list: Some(Listed { day: r.day, sport: r.sport.clone(), live: r.live, fee: r.fee.is_some(), odds: r.odds.clone(), id: r.id.clone() }) };
        x.close(r, now);
        x
    }
    /// How a row says it ended. A list has days and no hours, so it's written down as noon.
    fn close(&mut self, r: &Row, now: i64) {
        let at = r.day.map_or(now, |d| d * 86_400_000 + 17 * 3_600_000);
        // They may have bought more of it since that list.
        if self.list.is_some() && self.sales.is_empty() { (self.shares, self.price, self.cost, self.fee) = (r.shares, r.price, r.cost, r.fee.unwrap_or(0.0)) }
        match r.end { bring::End::Open => {} bring::End::Paid(p) => self.finish(p, true, at), bring::End::Sold(got) => { self.sales.push(Sale { shares: self.left(), got, fee: 0.0, at }); self.end = Some(End { paid: None, at, told: false }) } }
    }
    fn day(&self) -> Option<i64> { match &self.list { Some(l) => l.day, None if self.to.slug.is_empty() => bring::dated(&self.to.title, time::et(self.at).n), None => Some(time::et(if self.to.game { self.to.start } else { self.at }).n) } }
    fn clue(&self) -> Clue<'_> { Clue { day: self.day(), game: &self.to.title, pick: if self.to.pick == self.to.title { "" } else { &self.to.pick }, sport: self.list.as_ref().map_or(&self.to.cat, |l| &l.sport), event: if self.list.is_some() { "" } else { &self.to.event }, alone: self.list.is_none() && (self.day().is_none() || !self.to.slug.is_empty() && !self.to.game) } }
    /// Ours always know their fee. Many lists don't say it, and then it isn't zero.
    fn says(&self) -> bool { self.list.as_ref().is_none_or(|l| l.fee) }
    fn left(&self) -> f64 { (self.shares - self.sales.iter().map(|s| s.shares).sum::<f64>()).max(0.0) }
    fn back(&self) -> f64 { self.sales.iter().map(|s| s.got).sum() }
    fn sell(&mut self, shares: f64, price: f64, line: bool, now: i64) -> Result<f64, String> {
        if self.end.is_some() { return Err("This bet is over already.".into()) }
        let (p, n) = (good(price)?, cent(shares));
        if n < 0.01 || n > self.left() + 0.005 { return Err(format!("You have {} shares of it left, by what’s written down.", count(self.left()))) }
        let f = right_away(self.to.rate, n, p, line);
        let got = cent(n * p) - f;
        self.sales.push(Sale { shares: n, got, fee: f, at: now });
        if self.left() < 0.005 { self.end = Some(End { paid: None, at: now, told: false }) }
        Ok(got)
    }
    fn finish(&mut self, paid: f64, told: bool, now: i64) { if self.end.is_none() { self.end = Some(End { paid: Some(paid), at: now, told }) } }
    /// Take back the last thing they said about how it went. What Polymarket said stays.
    fn undo(&mut self) -> bool {
        if self.end.is_some_and(|e| e.told) { self.end = None; return true }
        if self.end.is_some_and(|e| e.paid.is_some()) || self.sales.pop().is_none() { return false }
        self.end = None;
        true
    }
    /// A mistake in what was written. How it went stays as it was.
    fn fix(&mut self, shares: f64, price: f64, cost: Option<f64>, line: bool, during: bool) -> Result<(), String> {
        let new = Entry::new(self.to.clone(), "", Much::Shares(shares), price, line, during, self.at)?;
        let sold = self.shares - self.left();
        if new.shares < sold - 0.005 { return Err(format!("You wrote down that you sold {} shares, so it can’t be fewer. Take that sale back first.", count(sold))) }
        // What's sold out stays sold out only if there's nothing more to sell.
        if self.end.is_some_and(|e| e.paid.is_none()) && new.shares > sold + 0.005 { return Err("You wrote down that you sold all of it. Take that sale back first.".into()) }
        if cost.is_some_and(|c| !(0.0..=1_000_000.0).contains(&c)) { return Err("What it cost in all is a number of dollars.".into()) }
        // More than the shares cost is the fee, and it can't be under zero.
        let (cost, f) = cost.map_or((new.cost, new.fee), |c| (cent(c), (cent(c) - cent(new.shares * new.price)).max(0.0)));
        (self.shares, self.price, self.cost, self.fee, self.line, self.during, self.fixed) = (new.shares, new.price, cost, f, line, during, true);
        Ok(())
    }
    /// The price when the game started, or why there's none.
    fn kick(&self, paid: Option<f64>, c: Clock) -> Kick {
        if self.to.slug.is_empty() { return Kick::no(Gap::Hand) }
        if self.to.game && self.during { return Kick::no(Gap::During) }
        if self.to.game && self.at >= self.to.start { return Kick::no(Gap::Late) }
        let mut k = self.kick;
        k.end(&self.to, paid, c);
        k
    }
    /// The same shape as a finished practice bet, so one set of rules judges both.
    fn past(&self, pace: f64) -> Option<Past> {
        let e = self.end?;
        let tale = Tale { shares: self.shares, spent: self.cost, fee: self.fee + self.sales.iter().map(|s| s.fee).sum::<f64>(), back: self.back() + self.left() * e.paid.unwrap_or(0.0), kick: self.kick(e.paid, Clock { now: e.at, pace }), ..Tale::default() };
        Some(Past { cat: self.to.cat.clone(), event: self.to.event.clone(), slug: self.to.slug.clone(), title: self.to.title.clone(), pick: self.to.pick.clone(), at: self.at, end: e.at, paid: e.paid, tale })
    }
    fn how(&self) -> &'static str { match self.end { None => "still open", Some(End { paid: None, .. }) => "sold", Some(End { paid: Some(p), .. }) => if p > 0.995 { "won" } else if p < 0.005 { "lost" } else { "paid part" } } }
}
/// Everything that ended, oldest first. A list says a team and a day at most, so what's on one game is found by its names.
fn bets(l: &[Entry]) -> Vec<Bet> {
    let l: Vec<(&Entry, Past)> = l.iter().rev().filter_map(|x| Some((x, x.past(place::pace())?))).collect();
    let spots = if l.iter().any(|x| x.0.list.is_some()) { same::spots(&l.iter().map(|x| x.0.clue()).collect::<Vec<_>>()) } else { l.iter().map(|x| same::Spot { event: x.1.event.clone(), sport: x.0.to.cat.clone(), named: true, ..same::Spot::default() }).collect() };
    let mut o: Vec<Bet> = l.into_iter().zip(spots).map(|((x, mut p), s)| {
        if x.list.is_some() && !s.market.is_empty() { (p.slug, p.pick) = (format!("{} {}", s.event, s.market), s.side) }
        p.event = s.event;
        Bet { past: p, day: x.day(), sport: s.sport, live: x.list.as_ref().map_or(x.to.game.then_some(x.during), |l| l.live), fee: x.list.as_ref().is_none_or(|l| l.fee), named: s.named }
    }).collect();
    o.sort_by_key(|b| b.past.end);
    o
}
fn over(l: &[Entry]) -> Vec<Past> { bets(l).into_iter().map(|b| b.past).collect() }

/* ---------- the file ---------- */
#[derive(Serialize, Deserialize, Default)]
struct Pages { v: u32, list: Vec<Entry> }
type Chance = Arc<(Vec<Past>, Vec<f64>, Beat)>;
/// Files with bets from a list in them. An older version would open one, forget what the list said, and count games wrong.
const LISTS: u32 = 2;
#[derive(Default)]
pub struct Notes { /* newest first */ list: Mutex<Vec<Entry>>, /* the long side's price, when the app last looked at it */ now: Mutex<HashMap<String, f64>>, asked: Mutex<HashMap<String, i64>>, /* goes up with every change, so what takes long is only counted once */ turn: Mutex<u64>, /* what chance does with exactly these bets */ dice: Mutex<Option<(u64, Chance)>>, answer: Mutex<Option<(u64, Arc<Answer>)>>, /* rows that wait for a yes */ pub desk: brought::Desk }
impl Notes {
    pub fn load(&self) -> Result<(), String> { let p = read::<Pages>(FILE)?.unwrap_or_default(); if p.v > LISTS { return Err(format!("{}: {}", place::folder().join(FILE).display(), crate::office::LATER)) } *lock(&self.list) = p.list; self.desk.load() }
    /// The bets, and how many changes there were before them.
    fn snap(&self) -> (u64, Vec<Entry>) { let l = lock(&self.list); (*lock(&self.turn), l.clone()) }
    fn see(&self) -> Vec<Entry> { self.snap().1 }
    /// Nothing counts until it's on disk.
    fn change<T>(&self, f: impl FnOnce(&mut Vec<Entry>) -> Result<T, String>) -> Result<T, String> {
        let mut l = lock(&self.list);
        let (mut new, bytes) = (l.clone(), |l: &[Entry]| serde_json::to_vec(&Pages { v: if l.iter().any(|x| x.list.is_some()) { LISTS } else { 1 }, list: l.to_vec() }).unwrap_or_default());
        let r = f(&mut new)?;
        let b = bytes(&new);
        if b != bytes(&l) { tokio::task::block_in_place(|| write(FILE, &b)).map_err(|_| "We couldn’t write that to disk, so nothing changed in your notebook.")?; *l = new; *lock(&self.turn) += 1; }
        Ok(r)
    }
    fn one<T>(&self, id: &str, f: impl FnOnce(&mut Entry) -> Result<T, String>) -> Result<T, String> { self.change(|l| f(l.iter_mut().find(|x| x.id == id).ok_or("That bet isn’t in your notebook anymore.")?)) }
    fn put(&self, x: Entry) -> Result<(), String> { self.change(|l| { if l.len() >= MOST { return Err(format!("Your notebook has {} bets, which is all it can hold. Download it as a CSV and remove some old ones first.", count(MOST as f64))) } l.insert(0, x); Ok(()) }) }
    fn worth(&self, x: &Entry) -> Option<f64> { lock(&self.now).get(&x.to.slug).map(|p| if x.to.long { *p } else { 1.0 - p }) }
    /// What these bets did, and what chance does with them. `turn` says which change they're from, so it's only counted once.
    fn judge(&self, turn: u64, l: &[Entry]) -> (Chance, Verdict) {
        let c = { let mut d = lock(&self.dice); match d.as_ref().filter(|x| x.0 == turn) { Some(x) => x.1.clone(), None => { let past = over(l); let (r, b) = (random(&past), beat(&past)); let c: Chance = Arc::new((past, r, b)); *d = Some((turn, c.clone())); c } } };
        let down = l.iter().filter(|x| x.end.is_none()).filter_map(|x| Some(x.cost - x.back() - self.worth(x)? * x.left())).sum();
        let v = verdict(&c.0, &c.1, down, 1);
        (c, v)
    }
    /// Good, or lucky? With thousands of bets it takes a moment, so this is only counted once too. And how many are still open.
    pub fn answer(&self) -> (Arc<Answer>, usize) {
        let ((turn, l), mut a) = (self.snap(), lock(&self.answer));
        let x = match a.as_ref().filter(|x| x.0 == turn) { Some(x) => x.1.clone(), None => { let x = Arc::new(tokio::task::block_in_place(|| honest::answer(&bets(&l)))); *a = Some((turn, x.clone())); x } };
        (x, l.iter().filter(|x| x.end.is_none()).count())
    }
    /// Every bet by what makes it the same one if it's brought again: this file's name for it, that key, the list's name for it, and if it's still open.
    pub fn known(&self) -> Vec<(String, String, String, bool)> { lock(&self.list).iter().rev().map(|x| (x.id.clone(), bring::key(x.day(), &x.to.pick, x.cost / x.shares, x.cost), x.list.as_ref().map_or(String::new(), |l| l.id.clone()), x.end.is_none())).collect() }
    /// The rows of a list they said yes to, all of them or none. `ends`: bets that were open here, and what the list says became of them.
    pub fn bring(&self, new: &[(&Row, &str)], ends: &[(&str, &Row)], now: i64) -> Result<(), String> {
        self.change(|l| {
            if l.len() + new.len() > MOST { return Err(format!("Your notebook can hold {} bets. It has {}, and these are {} more. Leave some out, or download it as a CSV and remove some old ones.", count(MOST as f64), count(l.len() as f64), count(new.len() as f64))) }
            for (id, r) in ends { if let Some(x) = l.iter_mut().find(|x| x.id == *id && x.end.is_none()) { x.close(r, now) } }
            let mut all: Vec<Entry> = new.iter().rev().map(|(r, by)| Entry::listed(r, by, now)).collect();
            all.append(l);
            *l = all;
            Ok(())
        })
    }
    /// What Polymarket settled since then, for the first page.
    pub fn ended(&self, since: i64) -> Vec<Past> { over(&self.see().into_iter().filter(|x| x.end.is_some_and(|e| e.at > since && !e.told && e.paid.is_some())).collect::<Vec<_>>()) }
}

/* ---------- following the price ---------- */
/// Games come in lists that every account shares. Anything else takes a request of its own, so it's one market at a time, and whoever bets goes first.
pub fn start(e: &App) { let e = e.clone(); tokio::spawn(async move { loop { look(&e).await; tokio::time::sleep(e.m.secs(10.0)).await } }); }
async fn look(e: &App) {
    let open: Vec<Target> = e.notes.see().into_iter().filter(|x| x.end.is_none() && !x.to.slug.is_empty()).map(|x| x.to).collect();
    if open.is_empty() { return }
    let c = Clock { now: time::now(), pace: e.m.pace };
    let mut due: Vec<(i64, String)> = { let mut a = lock(&e.notes.asked); a.retain(|k, _| open.iter().any(|t| t.slug == *k)); open.iter().map(|t| (a.get(&t.slug).copied().unwrap_or(0), t.slug.clone())).collect::<BTreeSet<_>>().into_iter().filter(|x| c.past(x.0, 55.0)).collect() };
    if due.is_empty() { return }
    for c in open.iter().filter(|t| t.game && due.iter().any(|d| d.1 == t.slug)).map(|t| t.cat.as_str()).collect::<BTreeSet<_>>().into_iter().filter_map(cat) { let m = e.m.clone(); e.m.soon(async move { let _ = m.events(c).await; }).await; }
    let mut alone = 0;
    due.retain(|(_, s)| e.m.shared(s) || { alone += 1; alone == 1 });
    let mut last = vec![];
    for (_, slug) in due {
        lock(&e.notes.asked).insert(slug.clone(), time::now());
        let Some((p, sure)) = e.m.worth(&slug).await else { continue };
        if sure { last.push((slug, p)) } else { lock(&e.notes.now).insert(slug, p); }
    }
    let now = time::now();
    // Without room on the disk nothing changes, and the next look tries again.
    let _ = e.notes.change(|l| { for x in l.iter_mut().filter(|x| x.end.is_none()) {
        x.kick.see(&x.to, e.m.glance(&x.to.event, &x.to.slug));
        if let Some((_, p)) = last.iter().find(|s| s.0 == x.to.slug) { x.finish(if x.to.long { *p } else { 1.0 - p }, false, now) }
    } Ok(()) });
}

/* ---------- buttons ---------- */
type St = State<App>;
#[derive(Deserialize)]
struct Fields { amount: f64, unit: String, price: f64, how: String, #[serde(default)] when: String }
impl Fields { fn much(&self) -> Much { if self.unit == "dollars" { Much::Dollars(self.amount) } else { Much::Shares(self.amount) } } fn line(&self) -> bool { self.how == "line" } }
#[derive(Deserialize)]
struct Mine { cat: String, event: String, slug: String, long: bool, #[serde(flatten)] f: Fields }
/// “100 shares of Hornets at 41¢. That’s $42.68 with Polymarket’s fee of $1.68.”
fn wrote(x: &Entry) -> String { format!("{} shares of {} at {}. That’s {}{}.", count(x.shares), x.to.full(), cents(x.price), money(x.cost), match (&x.list, x.fee > 0.004) { (None, true) => format!(" with Polymarket’s fee of {}", money(x.fee)), (Some(_), true) => format!(" with a fee of {}", money(x.fee)), (None, _) => ", with no fee".into(), _ => String::new() }) }
fn begun(ev: &Event, now: i64) -> bool { ev.sport() && (ev.start <= now || ev.period.is_some()) }
async fn add(State(e): St, _: Press, Json(b): Json<Mine>) -> Out {
    let ((ev, l), now) = (e.target(&b.cat, &b.event, &b.slug).await?, time::now());
    let x = Entry::new(Target::new(&ev, &l, b.long), "", b.f.much(), b.f.price, b.f.line(), begun(&ev, now) && b.f.when != "before", now)?;
    let t = wrote(&x);
    e.notes.put(x)?;
    say(format!("In your notebook: {t} Nothing was sent anywhere."))
}
#[derive(Deserialize)]
struct How { ended: String, #[serde(default)] each: Option<f64> }
impl How { fn paid(&self) -> Result<Option<f64>, String> { match self.ended.as_str() { "won" => Ok(Some(1.0)), "lost" => Ok(Some(0.0)), "paid" => self.each.filter(|x| (0.0..=1.0).contains(x)).map(Some).ok_or("Say what each share paid, from 0¢ to 100¢.".into()), _ => Ok(None) } } }
#[derive(Deserialize)]
struct Hand { title: String, pick: String, #[serde(flatten)] f: Fields, #[serde(flatten)] how: How }
fn line(s: &str) -> String { clean(s).chars().take(120).collect() }
/// A market Polymarket doesn't list anymore, so all we know is what they say. Two bets with the same name for the game count as one game.
fn by_hand(title: &str, pick: &str) -> Result<Target, String> {
    let (title, pick) = (line(title), line(pick));
    if title.is_empty() || pick.is_empty() { return Err("Write the game or question, and what you bought.".into()) }
    Ok(Target { cat: String::new(), league: String::new(), event: format!("hand:{}", title.to_lowercase()), slug: String::new(), title, pick, long: true, start: 0, rate: FEE, tick: 0.01, game: false })
}
async fn hand(State(e): St, _: Press, Json(b): Json<Hand>) -> Out {
    let (now, paid) = (time::now(), b.how.paid()?);
    let mut x = Entry::new(by_hand(&b.title, &b.pick)?, "", b.f.much(), b.f.price, b.f.line(), false, now)?;
    if let Some(p) = paid { x.finish(p, true, now) }
    let t = wrote(&x);
    e.notes.put(x)?;
    say(format!("In your notebook: {t}"))
}
#[derive(Deserialize)]
struct Sold { shares: f64, price: f64, how: String }
async fn sell(State(e): St, _: Press, Path(id): Path<String>, Json(b): Json<Sold>) -> Out { let now = time::now(); let got = e.notes.one(&id, |x| x.sell(b.shares, b.price, b.how == "line", now))?; say(format!("Written down: you sold {} shares and got {}.", count(b.shares), money(got))) }
async fn end(State(e): St, _: Press, Path(id): Path<String>, Json(b): Json<How>) -> Out {
    let (now, p) = (time::now(), b.paid()?.ok_or("Say how it ended.".to_string())?);
    e.notes.one(&id, |x| if x.end.is_some() { Err("This bet is over already.".into()) } else { x.finish(p, true, now); Ok(()) })?;
    say("Written down, and marked as told by you.")
}
#[derive(Deserialize)]
struct Right { shares: f64, price: f64, #[serde(default)] cost: Option<f64>, how: String, #[serde(default)] when: String }
async fn fix(State(e): St, _: Press, Path(id): Path<String>, Json(b): Json<Right>) -> Out { let t = e.notes.one(&id, |x| { x.fix(b.shares, b.price, b.cost, b.how == "line", b.when == "during")?; Ok(wrote(x)) })?; say(format!("Fixed: {t}")) }
async fn undo(State(e): St, _: Press, Path(id): Path<String>) -> Out { e.notes.one(&id, |x| if x.undo() { Ok(()) } else { Err("There’s nothing to take back.".into()) })?; say("Taken back.") }
async fn remove(State(e): St, _: Press, Path(id): Path<String>) -> Out { e.notes.change(|l| { l.retain(|x| x.id != id); Ok(()) })?; say("Removed from your notebook.") }

/* ---------- what an agent can do ---------- */
/// Read the notebook, or write one bet in it. There's nothing here to change or remove one, not even its own.
pub async fn tool(e: &App, by: &str, a: &Value) -> Result<String, String> {
    if a["market"].is_null() { return if a.as_object().is_some_and(|o| !o.is_empty()) { Err("Missing: market. To write a bet down, give market, pick, shares or paid_usd, and price_cents. To read the notebook, give nothing.".into()) } else { Ok(read_out(e)) } }
    let ((ev, l, long), now) = (agents::side(e, a).await?, time::now());
    let much = match (agents::number(&a["shares"]), agents::number(&a["paid_usd"])) { (Some(n), None) => Much::Shares(n), (None, Some(x)) => Much::Dollars(x), _ => return Err("Give shares or paid_usd, one of the two. Ask the customer if they didn’t say.".into()) };
    let price = agents::number(&a["price_cents"]).ok_or("Missing: price_cents, what the customer paid for a share before the fee. Ask them, and don’t guess.")? / 100.0;
    let during = match (begun(&ev, now), a["bought"].as_str()) { (false, _) | (_, Some("before_start")) => false, (_, Some("during_game")) => true, _ => return Err("The game has started. Ask the customer if they bought before_start or during_game, and give that as bought.".into()) };
    let by = if by.trim().is_empty() { "An agent" } else { by };
    let x = Entry::new(Target::new(&ev, &l, long), by, much, price, a["waited_in_line"].as_bool().unwrap_or(false), during, now)?;
    // Agents ask again when an answer is slow, and people don't buy the very same thing twice in ten minutes.
    if e.notes.see().iter().any(|y| y.by == x.by && y.to.slug == x.to.slug && y.to.long == x.to.long && y.shares == x.shares && y.price == x.price && now - y.at < 600_000) { return Err("You already wrote that one down a moment ago, so nothing changed. If the customer bought it twice, they can add it on the Notebook page.".into()) }
    let t = wrote(&x);
    e.notes.put(x)?;
    Ok(format!("Written in the customer’s notebook, marked as written by you: {t} Nothing was bought or sold: this only remembers what they told you. Only they can fix or remove it, on the Notebook page."))
}
fn read_out(e: &App) -> String {
    let (turn, l) = e.notes.snap();
    if l.is_empty() { return "The customer’s notebook of real bets is empty. Real bets they made themselves on Polymarket go here, when they tell you about one.".into() }
    let (c, v) = e.notes.judge(turn, &l);
    let (past, _, b) = &*c;
    let made: f64 = past.iter().map(|p| p.tale.made()).sum();
    let mut o = vec![format!("The customer’s notebook: real bets they made themselves on Polymarket, as they were written down. Willcall can’t see their account there, so bets nobody wrote down are missing. This isn’t practice money. {} finished: {} {}.", past.len(), if made < 0.0 { "lost" } else { "made" }, money(made.abs())), format!("{}. {}", scores::words(&v).0, scores::words(&v).1), format!("Against the last price: {} {}{}", b.says("they"), b.luck(1), b.out().map_or(String::new(), |x| format!(" {x}")))];
    for x in l.iter().take(40) {
        let p = x.past(place::pace());
        o.push(format!("- {}: {} shares of {} ({}) at {}, {} in all with the fee. {}{}{}", x.on(), count(x.shares), x.to.full(), x.to.title, cents(x.price), money(x.cost), match &p { Some(p) => format!("It {}, and {} came back.", ended(x), money(p.tale.back)), None => x.worth_now(e).map_or("Still open.".into(), |w| format!("Still open, worth about {} now.", money(w))) }, p.and_then(|p| told(&p.tale, "They")).map_or(String::new(), |t| format!(" {t}")), if x.by.is_empty() { String::new() } else { format!(" Written down by {}.", x.by) }));
    }
    if l.len() > 40 { o.push("Older ones are on the Notebook page.".into()) }
    o.join("\n")
}
impl Entry {
    /// Its day, the way people say it. A list can leave it out.
    fn on(&self) -> String { match &self.list { Some(l) => l.day.map_or("No date".into(), |d| { let t = d * 86_400_000 + 17 * 3_600_000; if time::et(t).y == time::et(self.at).y { time::date(t) } else { format!("{}, {}", time::date(t), time::et(t).y) } }), None => time::date(self.at) } }
}
impl Entry { fn worth_now(&self, e: &App) -> Option<f64> { Some(e.notes.worth(self)? * self.left()) } }
fn ended(x: &Entry) -> String { format!("{}{}", match x.how() { "sold" => "was sold", h => h }, if x.end.is_some_and(|e| e.told) { " (the customer said so)" } else { "" }) }

/* ---------- pages ---------- */
fn tag() -> Html { html! { span.cash.noted { "Real money, as written down" } } }
fn author(x: &Entry) -> Html { html! { @if !x.by.is_empty() { p.sm { "Written down by an agent, “" (x.by) "”" @if x.fixed { ", and fixed by you" } "." } } } }
/// Right away or in line, which is also how we know if there was a fee.
fn way(x: Option<&Entry>, name: &str, line: bool) -> Html { html! { @if x.is_some_and(|x| x.list.is_some()) { input type="hidden" data-j="how" value="now"; } @else { label { (name) select data-j="how" { option value="now" selected[!line] { "Right away, with a fee" } option value="line" selected[line] { "By waiting in line, no fee" } } } } } }
fn cost(p: Option<f64>, label: &str) -> Html { html! { label { (label) span.unit.after { i { "¢" } input data-j="price:cents" inputmode="decimal" autocomplete="off" required value=(p.map_or(String::new(), |p| cents(p).replace('¢', ""))); } } } }
fn many() -> Html { html! { label.many { "How much you bought" span { input data-j="amount:num" inputmode="decimal" autocomplete="off" required placeholder="100"; select data-j="unit" aria-label="Shares or dollars" { option value="shares" { "shares" } option value="dollars" { "dollars in all" } } } } } }
fn when(during: bool) -> Html { html! { label { "When you bought it" select data-j="when" { option value="before" selected[!during] { "Before the game started" } option value="during" selected[during] { "During the game" } } } } }
/// On a market's page: two fields and a button for each side.
pub fn here(e: &App, ev: &Event, l: &Line, book: impl Fn(bool) -> Option<View>, now: i64) -> Html {
    let have: Vec<Entry> = e.notes.see().into_iter().filter(|x| x.to.slug == l.slug).collect();
    html! { details.fold #mine open[!have.is_empty()] { summary { "Bought this yourself on Polymarket?" } div.stack { p { "Write it down in your " a href="/notebook" { "notebook" } ", and Willcall follows it to the end. It’s only a note: nothing here buys, sells or reaches Polymarket." }
        @if !have.is_empty() { ul { @for x in &have { li.sm { "In your notebook: " (count(x.shares)) " shares of " (x.to.pick) " at " (cents(x.price)) @if x.end.is_some() { ", " (ended(x).replace("the customer", "you")) } "." } } } }
        div.side-by { @for long in [true, false] { @let to = Target::new(ev, l, long); form.stack data-do="/api/notebook" data-clear data-body=(json!({ "cat": ev.cat, "event": ev.id, "slug": l.slug, "long": long })) { h3 { (to.pick) }
            div.each { (many()) (cost(book(long).and_then(|v| v.sell.first().map(|x| x.0)), "Price of a share, before the fee")) }
            div.each { (way(None, "How you bought it", false)) @if begun(ev, now) { (when(!ev.over())) } }
            div { button.btn type="submit" { "Write it down" span.sr { ": " (to.pick) } } } } } }
        p.sm.mut { "Dollars are everything you paid, with the fee in it. For shares, Willcall adds Polymarket’s fee by itself." }
    } } }
}
/// Everything that can be said about one bet later.
fn forms(x: &Entry, now: Option<f64>) -> Html {
    let to = |what: &str| format!("/api/notebook/{}/{what}", x.id);
    let usual = Entry::new(x.to.clone(), "", Much::Shares(x.shares), x.price, x.line, false, 0).map_or(x.cost, |y| y.cost);
    html! { details { summary.small { (if x.end.is_none() { "Sold it, or something’s wrong?" } else { "Something’s wrong?" }) } div.stack.wide style="margin-top:14px" {
        @if x.end.is_none() {
            form.stack data-do=(to("sell")) { h3 { "I sold it, or some of it" } div.each { label { "Shares you sold" input data-j="shares:num" inputmode="decimal" autocomplete="off" required value=(count(x.left()).replace(',', "")); } (cost(now, "Price of a share, before the fee")) } (way(Some(x), "How you sold it", false)) div { button.btn.small type="submit" { "Write the sale down" } } }
            form.stack data-do=(to("end")) { h3 { "I know how it ended" } @if !x.to.slug.is_empty() { p.sm.mut { "Willcall asks Polymarket by itself. Only say it if that never comes, and it’s marked as told by you." } } (outcome(false)) div { button.btn.small type="submit" { "Write down how it ended" } } }
        }
        form.stack data-do=(to("fix")) { h3 { "I wrote it down wrong" } div.each { label { "Shares you bought" input data-j="shares:num" inputmode="decimal" autocomplete="off" required value=(count(x.shares).replace(',', "")); } (cost(Some(x.price), "Price of a share, before the fee")) label { "Cost in all, if you know better" span.unit { i { "$" } input data-j="cost:num" inputmode="decimal" autocomplete="off" placeholder=(count(usual)) value=(if (x.cost - usual).abs() > 0.015 { count(x.cost).replace(',', "") } else { String::new() }); } } } div.each { (way(Some(x), "How you bought it", x.line)) @if x.to.game { (when(x.during)) } } div { button.btn.small type="submit" { "Fix it" } } }
        div.row { @if x.end.is_some_and(|e| e.told) || (x.end.is_none_or(|e| e.paid.is_none()) && !x.sales.is_empty()) { button.btn.small type="button" data-do=(to("undo")) { (if x.end.is_some_and(|e| e.told) { "Take back how it ended" } else { "Take back the last sale" }) } }
            button.btn.small.stop type="button" data-do=(to("remove")) data-ask={ "Remove " (count(x.shares)) " shares of " (x.to.pick) " from your notebook? Your bet at Polymarket stays as it is." } { "Remove" } }
    } } }
}
fn outcome(open: bool) -> Html { html! { div.each { label { "How it ended" select data-j="ended" { @if open { option value="open" { "It’s still open" } } option value="won" { "Won, $1 a share" } option value="lost" { "Lost, nothing" } option value="paid" { "Called off, or something else" } } } label { "If something else, a share paid" span.unit.after { i { "¢" } input data-j="each:cents" inputmode="decimal" autocomplete="off"; } } } } }
fn name(x: &Entry) -> Html { html! { b.mid { (x.to.pick) } p.sm { @if x.to.slug.is_empty() { (x.to.title) } @else { a href={ "/market/" (x.to.cat) "/" (x.to.event) "/" (x.to.slug) } { (x.to.title) } } } } }
fn opened(x: &Entry, price: Option<f64>, now: i64) -> Html {
    html! { article.box.stack { div.split { div { (name(x)) @if x.to.game { p.sm.mut { (if x.to.start > now { time::when(x.to.start, now) } else { "Started".into() }) } } } (tag()) }
        dl.sum { div { dt { "Shares" } dd { (count(x.left())) @if !x.sales.is_empty() { " of " (count(x.shares)) } } } div { dt { "Paid, fee included" } dd { (money(x.cost)) } } @if !x.sales.is_empty() { div { dt { "Got from selling" } dd { (money(x.back())) } } } div { dt { "If it wins" } dd { (money(x.left())) } } @if let Some(p) = price { div { dt { "Worth now, at " (cents(p)) } dd { (money(p * x.left())) } } } }
        (author(x))
        @if x.to.slug.is_empty() { p.sm.mut { "You wrote this one by hand, so say how it ended when you know." } } @else if x.to.game && x.to.start <= now { p.sm.mut { "How it ended shows here a few minutes after Polymarket settles it." } }
        (forms(x, price)) } }
}
fn done(x: &Entry, p: &Past, now: i64) -> Html {
    let t = &p.tale;
    if let Some(l) = &x.list { return html! { li.stack.tight { div.split { div { b { (x.to.pick) } @if x.to.title != x.to.pick { " " span.mut.sm { (x.to.title) } } } b.nb { (gain(t.made())) } }
        p.sm.mut { (x.on()) ": " (x.how()) ". " (money(t.spent)) " at " @if l.odds.is_empty() { (cents((x.price * 1000.0).round() / 1000.0)) } @else { (l.odds) } @if t.fee > 0.004 { ", with " (money(t.fee)) " in fees" } ". " (money(t.back)) " came back." }
        (author(x)) (forms(x, None)) } } }
    html! { li.stack.tight { div.split { div { b { (x.to.pick) } " " span.mut.sm { (x.to.title) } } b.nb { (gain(t.made())) } }
        p.sm.mut { (stamp(p.end, now)) ": " (x.how()) @if x.end.is_some_and(|e| e.told) { ". You said how it ended" } ". " (count(t.shares)) " shares at " (cents(x.price)) (if x.line { ", waited in line, for " } else { ", bought right away, for " }) (money(t.spent)) @if t.fee > 0.004 { ", with " (money(t.fee)) " in fees" } ". " (money(t.back)) " came back." }
        @if let Some(s) = told(t, "You") { p.sm { (s) } }
        (author(x)) (forms(x, None)) } }
}
/// One row of real next to practice.
fn row(name: &str, l: &[Past], v: &Verdict, b: &Beat, says: bool) -> Html {
    let (made, fees) = (l.iter().map(|p| p.tale.made()).sum::<f64>(), l.iter().map(|p| p.tale.fee).sum::<f64>());
    let w = scores::words(v);
    html! { tr { th scope="row" { (name) } td data-l="Won or lost" { b.mid { (gain(made)) } } td data-l="Bets finished" { (l.len()) } td data-l="Paid in fees" { @if says { (money(fees)) } @else { span.mut { "Not said" } } } td data-l="Against the last price" { @if b.games > 0 { (scores::points(b)) br; span.sm.mut { (b.games) (if b.games == 1 { " game" } else { " games" }) } } @else { span.mut { "Nothing yet" } } } td.luck data-l="Skill or luck?" { b { (w.0) } br; span.sm.mut { (w.1) } } } }
}
#[derive(Deserialize, Default)]
struct Look { #[serde(default)] q: String }
/// Games and questions that match, also the ones that just ended.
async fn search(e: App, q: String) -> Vec<Event> {
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(Into::into).collect();
    let mut set = tokio::task::JoinSet::new();
    for c in &CATS { let (m, c): (_, &'static Cat) = (e.m.clone(), c); set.spawn(async move { m.events(c).await }); }
    let mut l: Vec<Event> = set.join_all().await.into_iter().flatten().flat_map(|l| l.iter().filter(|x| agents::matches(x, &words)).cloned().collect::<Vec<_>>()).collect();
    l.sort_by_key(|x| (!x.sport(), x.start));
    l.truncate(12);
    l
}
async fn page(State(e): St, h: HeaderMap, Query(q): Query<Look>) -> Response {
    if !e.known(&h) { return stranger() }
    let found = if q.q.trim().is_empty() { None } else { Some(welcome::patient(search(e.clone(), q.q.clone())).await) };
    let ((turn, l), now) = (e.notes.snap(), time::now());
    let (c, v) = e.notes.judge(turn, &l);
    let (past, _, b) = &*c;
    let (open, over): (Vec<&Entry>, Vec<&Entry>) = l.iter().partition(|x| x.end.is_none());
    let mut over: Vec<(&Entry, Past)> = over.into_iter().filter_map(|x| Some((x, x.past(place::pace())?))).collect();
    over.sort_by_key(|x| -x.1.end);
    let (made, said) = (past.iter().map(|p| p.tale.made()).sum::<f64>(), l.iter().filter(|x| x.end.is_some_and(|e| e.told)).count());
    let (first, says) = (l.is_empty(), l.iter().filter(|x| x.says()).count());
    // Open bets that came from a list have no price to follow, so nothing changes by itself.
    let one = html! { section.stack { h2 { (if first { "Or write one bet down" } else { "Write a bet down" }) }
                    form.row method="get" action="/notebook" { label.grow { span.sr { "Find it" } input type="search" name="q" value=(q.q) placeholder="Team, city or topic"; } button.btn.go { "Find it" } }
                    @match &found { None => {}, Some(None) => p.note { (welcome::SLOW) }, Some(Some(f)) if f.is_empty() => p { "Nothing listed matches “" (q.q) "”. If it’s over, write it by hand." },
                        Some(Some(f)) => ul.list { @for ev in f { li.stack.tight { div.split { b { (ev.title) } @if ev.sport() { span.sm.mut.nb { (if ev.over() { "Over".into() } else if begun(ev, now) { "Playing now".into() } else { time::when(ev.start, now) }) } } } div.row { @for x in ev.lines.iter().take(4) { a href={ "/market/" (ev.cat) "/" (ev.id) "/" (x.slug) "#mine" } { (if ev.game || x.name.is_empty() { "Write it down" } else { &x.name }) } } } } } } }
                    details { summary { "It isn’t listed anymore: write it by hand" } form.stack data-do="/api/notebook/hand" data-clear style="margin-top:12px" {
                        div.each { label { "Game or question" input data-j="title" required maxlength="120" autocomplete="off" placeholder="Hornets at Magic, Dec 23"; } label { "What you bought" input data-j="pick" required maxlength="120" autocomplete="off" placeholder="Hornets"; } }
                        div.each { (many()) (cost(None, "Price of a share, before the fee")) } (way(None, "How you bought it", false)) (outcome(true)) div { button.btn type="submit" { "Write it down" } } p.sm.mut { "Willcall can’t check these, so they’re marked as told by you." } } }
                } };
    shell("Your notebook", "notebook", if l.iter().any(|x| x.end.is_none() && !x.to.slug.is_empty()) { 5 } else { 0 }, html! { div.stack.wide {
        @if first { div { h1 { "Were you good, or lucky?" } p { "Bring the real bets you made yourself, and see what fees and luck did to them. " (crate::place::NAME) " can’t see your account there, so it only knows what you write here. Nothing on this page buys or sells." } } }
        @else { div.till-top { div { h1 { "Your notebook" } p { "Real bets you made yourself. " (crate::place::NAME) " can’t see your account there, so it only knows what you write here. Nothing on this page buys or sells." } } a.btn href="/notebook/csv" download { "Download as CSV" } } }
        (brought::waiting(&e))
        @if !first { dl.facts { div { dt { "won or lost, on what’s finished" } dd { (gain(made)) } } div { dt { "bets finished" } dd { (count(past.len() as f64)) } } div { dt { "paid in fees" @if says > 0 && says < l.len() { ", on the bets that say it" } } dd { (if says == 0 { "Not said".into() } else { money(l.iter().map(|x| x.fee + x.sales.iter().map(|s| s.fee).sum::<f64>()).sum::<f64>()) }) } } div { dt { "paid for open bets" } dd { (money(open.iter().map(|x| x.cost).sum::<f64>())) } } } }
        @if !past.is_empty() { section.stack { div { h2 { "Next to your practice" } p { "Finished bets only. The two never mix, and neither counts for the other." } } (table(&e, past, &v, b, says > 0)) } }
        @if first { div.cols { (brought::door(true)) (brought::pictures()) } }
        div.cols {
            div.stack.wide {
                (one)
                @if !open.is_empty() { section.stack { h2 { "Open bets" } @for x in &open { (opened(x, e.notes.worth(x), now)) } } }
                @if !over.is_empty() { section.stack { h2 { "Finished bets" } ul.list { @for (x, p) in over.iter().take(30) { (done(x, p, now)) } } @if over.len() > 30 { details { summary { "Older" } ul.list { @for (x, p) in over.iter().skip(30).take(170) { (done(x, p, now)) } } } } @if over.len() > 200 { p.sm.mut { "The older ones are in the CSV." } } } }
            }
            div.stack.wide {
                @if l.is_empty() { section.tint.stack { h2 { "What it tells you" } ul.steps.dots { li { "What your bets made after fees." } li { "If you buy better than the price when the game starts. That says something after " (crate::start::GAMES) " games." } li { "If luck could explain your results." } } p { "An agent can write one down too. Tell it: “I bought 100 Hornets at 41¢.”" } } }
                @else {
                    section.tint.stack { @let w = scores::words(&v); h2 { (w.0) } p { (w.1) } @if !past.is_empty() { p { a href="/notebook/luck" { "Good, or lucky? See the whole answer" } } } p.sm.mut { "It only judges the bets that are written down. Leave out the losers, and it’s wrong." @if said > 0 { " You said how " (said) " of them ended." } } }
                    (scores::bought(b, 1, "you"))
                    details open[c.0.is_empty()] { summary { "Bring a whole list" } div style="margin-top:12px" { (brought::door(false)) } }
                }
                p.sm.mut { "“Start over” in practice never touches this page. It’s kept in notebook.json, in " span.path { (place::folder().display()) } "." }
            }
        }
    } })
}
fn table(e: &App, past: &[Past], v: &Verdict, b: &Beat, says: bool) -> Html {
    let (pv, pb) = scores::own(e);
    html! { table.board { thead { tr { @for x in ["", "Won or lost", "Bets finished", "Paid in fees", "Against the last price", "Skill or luck?"] { th scope="col" { (x) } } } } tbody { (row("Real, from your notebook", past, v, b, says)) (row("Practice money", &e.see().history.past, &pv, &pb, true)) } } }
}
fn csv(l: &[Entry]) -> String {
    let mut o = String::from("\u{feff}written down (New York time),game starts (New York time),market,pick,how,shares,price before the fee,paid with fees,of that and of selling: fees,got back,result,how it ended,who said how it ended,ended (New York time),paid a share with fees,price when the game started,no such price because it,written down by\r\n");
    for x in l.iter().rev() {
        let p = x.past(place::pace());
        let t = p.as_ref().map(|p| &p.tale);
        o += &format!("{},{},{},{},{},{:.2},{:.4},{:.2},{},{:.2},{},{},{},{},{:.4},{},{},{}\r\n", day(x.at), if x.to.game { day(x.to.start) } else { String::new() }, cell(&x.to.title), cell(&x.to.pick), if x.list.is_some() { "from a list" } else if x.line { "waited in line" } else { "bought right away" }, x.shares, x.price, x.cost, if x.list.as_ref().is_some_and(|l| !l.fee) && x.fee < 0.005 { String::new() } else { format!("{:.2}", t.map_or(x.fee, |t| t.fee)) }, t.map_or(x.back(), |t| t.back), t.map_or(String::new(), |t| format!("{:.2}", t.made())), x.how(), match x.end { None => "", Some(e) if e.told || e.paid.is_none() => "you", _ => "Polymarket" }, match (&x.list, x.end) { (_, None) => String::new(), (None, Some(e)) => day(e.at), (Some(l), Some(e)) => l.day.map_or(String::new(), |_| day(e.at)[..10].into()) }, x.cost / x.shares, t.and_then(|t| t.kick.price()).map_or(String::new(), |p| format!("{p:.4}")), cell(t.and_then(|t| t.kick.why()).map_or("", |g| g.why())), cell(if x.by.is_empty() { "you" } else { &x.by }));
    }
    o
}
async fn take(State(e): St, h: HeaderMap) -> Response {
    if !e.known(&h) { return pages::stranger() }
    ([(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"willcall-notebook.csv\"")], csv(&e.notes.see())).into_response()
}
pub fn routes() -> Router<App> {
    Router::new().route("/notebook", get(page)).route("/notebook/csv", get(take)).route("/api/notebook", post(add)).route("/api/notebook/hand", post(hand)).route("/api/notebook/{id}/sell", post(sell)).route("/api/notebook/{id}/end", post(end))
        .route("/api/notebook/{id}/fix", post(fix)).route("/api/notebook/{id}/undo", post(undo)).route("/api/notebook/{id}/remove", post(remove)).merge(brought::routes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    const T: i64 = 1_798_070_400_000;
    fn to(long: bool) -> Target { Target { cat: "nba".into(), league: "nba".into(), event: "g".into(), slug: "m".into(), title: "Hornets at Magic".into(), pick: if long { "Hornets" } else { "Magic" }.into(), long, start: T, rate: 0.0695, tick: 0.01, game: true } }
    fn wrote(much: Much, p: f64, line: bool) -> Entry { Entry::new(to(true), "", much, p, line, false, T - 1000).unwrap() }
    #[test]
    fn the_fee_is_asked_in_one_way() {
        // 100 shares at 41¢: $41, and 0.0695 × 100 × 0.41 × 0.59 = $1.68.
        let x = wrote(Much::Shares(100.0), 0.41, false);
        assert_eq!((x.cost, x.fee), (42.68, 1.68));
        assert_eq!((wrote(Much::Shares(100.0), 0.41, true).cost, wrote(Much::Shares(100.0), 0.41, true).fee), (41.0, 0.0));
        // $42.68 in all, with the fee, are the same 100 shares.
        let y = wrote(Much::Dollars(42.68), 0.41, false);
        assert_eq!((y.shares, y.cost, y.fee), (100.0, 42.68, 1.68));
        for (m, p) in [(Much::Shares(100.0), 0.0041), (Much::Shares(100.0), 41.0), (Much::Shares(f64::NAN), 0.41), (Much::Shares(-1.0), 0.41), (Much::Dollars(0.0), 0.41), (Much::Shares(1e9), 0.41)] { assert!(Entry::new(to(true), "", m, p, false, false, T).is_err()) }
    }
    #[test]
    fn selling_ending_and_taking_it_back() {
        let mut x = wrote(Much::Shares(100.0), 0.41, false);
        assert!(x.sell(100.02, 0.5, false, T).is_err() && x.sell(0.0, 0.5, false, T).is_err());
        // 40 at 50¢ are $20, less 0.0695 × 40 × 0.25 = 70¢.
        assert!((x.sell(40.0, 0.5, false, T + 1).unwrap() - 19.30).abs() < 1e-9 && x.left() == 60.0 && x.end.is_none());
        let mut w = x.clone();
        w.finish(1.0, false, T + 2);
        let p = w.past(1.0).unwrap();
        assert!((p.tale.back - 79.30).abs() < 1e-9 && (p.tale.fee - 2.38).abs() < 1e-9 && w.how() == "won" && !w.undo() && w.sell(1.0, 0.5, false, T).is_err());
        // The rest by waiting: no fee, and it's over. Taking that back opens it again.
        assert!(x.sell(60.0, 0.6, true, T + 3).unwrap() == 36.0 && x.how() == "sold");
        assert!(x.undo() && x.end.is_none() && x.left() == 60.0 && x.undo() && x.left() == 100.0 && !x.undo());
        // Called off: each share gives back what it cost. They said it, so they can take it back.
        x.finish(0.41, true, T + 4);
        assert!(x.how() == "paid part" && x.undo() && x.end.is_none());
    }
    #[test]
    fn mistakes_can_be_fixed() {
        let mut x = wrote(Much::Shares(100.0), 0.41, false);
        x.fix(200.0, 0.40, None, true, false).unwrap();
        assert!((x.shares, x.price, x.cost, x.fee, x.fixed) == (200.0, 0.40, 80.0, 0.0, true));
        x.fix(200.0, 0.40, Some(83.5), false, false).unwrap();
        assert_eq!((x.cost, x.fee), (83.5, 3.5));
        x.sell(150.0, 0.5, true, T).unwrap();
        assert!(x.fix(100.0, 0.40, None, true, false).is_err() && x.fix(200.0, 40.0, None, true, false).is_err() && x.shares == 200.0);
        x.sell(50.0, 0.5, true, T).unwrap();
        assert!(x.fix(300.0, 0.40, None, true, false).is_err() && x.fix(200.0, 0.41, None, true, false).is_ok());
    }
    #[test]
    fn the_last_price_only_counts_when_we_were_there() {
        let g = |min: i64| Some(crate::start::Glance { mid: Some(0.43), at: T - min * 60_000, start: T, live: false });
        let over = |mut x: Entry| { x.kick.see(&x.to.clone(), g(1)); x.finish(1.0, false, T + 9_000_000); x.past(1.0).unwrap().tale.kick };
        assert_eq!(over(wrote(Much::Shares(1.0), 0.41, false)).price(), Some(0.43));
        let late = |during| Entry::new(to(true), "", Much::Shares(1.0), 0.41, false, during, T + 1).unwrap();
        assert_eq!((over(late(true)).why(), over(late(false)).why()), (Some(Gap::During), Some(Gap::Late)));
        let mut h = Entry::new(by_hand(" Hornets  at Magic ", "Hornets").unwrap(), "", Much::Shares(1.0), 0.41, false, false, T).unwrap();
        h.finish(1.0, true, T);
        assert_eq!((h.past(1.0).unwrap().tale.kick.why(), h.to.event.as_str()), (Some(Gap::Hand), "hand:hornets at magic"));
        assert!(by_hand("", "x").is_err());
    }
    #[test]
    fn both_sides_and_two_prices_are_one_game() {
        let mk = |long, p| { let mut x = Entry::new(to(long), "", Much::Shares(100.0), p, true, false, T - 1).unwrap(); x.finish(if long { 1.0 } else { 0.0 }, false, T + 1); x };
        let l = over(&[mk(true, 0.40), mk(true, 0.44), mk(false, 0.55)]);
        let v = verdict(&l, &random(&l), 0.0, 1);
        assert!(v.games == 1 && l.len() == 3 && (l.iter().map(|p| p.tale.back).sum::<f64>() - 200.0).abs() < 1e-9);
    }
    #[test]
    fn a_file_comes_back_as_it_was_and_no_name_is_a_formula() {
        let mut x = Entry::new(by_hand("=1+1", "@x").unwrap(), "Claude", Much::Shares(10.0), 0.41, false, false, T).unwrap();
        x.sell(4.0, 0.5, false, T).unwrap();
        let y: Entry = serde_json::from_str(&serde_json::to_string(&x).unwrap()).unwrap();
        assert_eq!(serde_json::to_string(&x).unwrap(), serde_json::to_string(&y).unwrap());
        let t = csv(&[x]);
        assert!(t.contains("\"'=1+1\",\"'@x\"") && t.ends_with("\"\",\"Claude\"\r\n") && t.lines().next().unwrap().split(',').count() == 18, "{t}");
    }
    fn row(t: &str) -> Row { bring::rows(&bring::open(t.as_bytes()).unwrap(), &bring::Opts::default(), 20_813).0.remove(0).unwrap() }
    #[test]
    fn a_bet_from_a_list_counts_like_the_others() {
        // The list says what they paid, so no fee is added, and its game is the one they followed that day.
        let x = Entry::listed(&row("12/23 Hornets -150 $30 W"), "", T);
        assert_eq!((x.cost, x.shares, x.fee, x.how(), x.on().as_str()), (30.0, 50.0, 0.0, "won", "Dec 23"));
        let mut y = wrote(Much::Shares(100.0), 0.41, false);
        // The rest of the tests bet on December 23 at 7 PM, and that's when this game is too.
        y.finish(1.0, false, T + 1);
        let l = [Entry::listed(&row("12/23 Magic +130 $10 L"), "", T), x, y.clone(), Entry::listed(&row("12/21 Hornets -150 $30 L"), "", T)];
        let b = bets(&l);
        assert_eq!(b.iter().map(|b| b.past.event.as_str()).collect::<HashSet<_>>().len(), 2);
        assert!(b.iter().filter(|b| b.past.event == "g").count() == 3 && b.iter().all(|b| b.sport == "nba") && b.iter().filter(|b| b.fee).count() == 1);
        // Hornets and Magic can't both win.
        let (a, z) = (b.iter().find(|b| b.past.tale.spent == 30.0 && b.past.event == "g").unwrap(), b.iter().find(|b| b.past.tale.spent == 10.0).unwrap());
        assert!(a.past.slug == z.past.slug && a.past.pick != z.past.pick);
        // Without a list in it, a notebook is judged and written the way it always was.
        assert!(over(&[y.clone()])[0].event == "g" && over(&[y.clone()])[0].slug == "m" && !serde_json::to_string(&y).unwrap().contains("\"list\""));
        // Cashed out is a sale, and it can be taken back.
        let mut s = Entry::listed(&row("12/3 Lakers -150 $50 cashed out $30"), "", T);
        assert!(s.how() == "sold" && s.back() == 30.0 && s.undo() && s.end.is_none());
    }
    #[test]
    fn our_own_file_can_be_brought_back() {
        let mut y = Entry::new(by_hand("Hornets at Magic, Dec 23", "Hornets").unwrap(), "", Much::Shares(100.0), 0.41, false, false, T).unwrap();
        y.finish(0.0, true, T);
        let l = [Entry::listed(&row("12/3 Lakers -150 $50 W"), "", T), Entry::listed(&row("Celtics 41c 100 shares lost"), "", T), Entry::listed(&row("12/4 Lakers -150 $50 cashed out $30"), "Claude", T), Entry::listed(&row("Bet,Price,Shares,Fee,Result\nBills,41¢,100,1.68,won\n"), "", T), y];
        let (r, _) = bring::rows(&bring::open(csv(&l).as_bytes()).unwrap(), &bring::Opts::default(), 20_813);
        for (x, r) in l.iter().rev().zip(r) { let r = r.unwrap(); assert_eq!((r.name(), r.cost, r.back(), r.fee), (x.to.pick.as_str(), x.cost, x.past(1.0).unwrap().tale.back, (x.fee > 0.0).then_some(x.fee))); if x.list.is_some() { assert_eq!(r.key(), bring::key(x.day(), &x.to.pick, x.cost / x.shares, x.cost)) } }
    }
    /// It remembers and reads prices. There's no road from here to an order, real or practice.
    #[test]
    fn the_notebook_has_no_way_to_bet() {
        let code = include_str!("notebook.rs").split("#[cfg(test)]").next().unwrap();
        for word in ["polymarket::", "vault", "try_out", "begin(", "Order", "house", "reqwest", "Idea", "practice::", "Practice {"] { assert!(!code.contains(word), "notebook.rs mentions {word}") }
        // What an agent reaches only adds.
        let tool = code.split("pub async fn tool(").nth(1).unwrap().split("\n}").next().unwrap();
        assert!(tool.matches("notes.").count() == 2 && tool.contains("notes.see()") && tool.contains("notes.put(x)"));
    }
}
