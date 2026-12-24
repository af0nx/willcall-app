//! A real account, as a plain machine: no network and no clock of its own, so every case can be tested.
//! The office asks `next` what to do, does it, and comes back with the answer.
//! An order is written down before it's sent, and once sent, only the exchange's word ends it.
use crate::{exchange::*, market::{Book, EPS, Event, Line, Res, View}, results::{History, Past, Tale}, start::Glance, states, time as tempo};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/* ---------- words and numbers ---------- */
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Note { pub at: i64, pub text: String }
/// $1,234.50
pub fn money(x: f64) -> String {
    let c = (x.abs() * 100.0).round() as u64;
    let w = (c / 100).to_string();
    let whole: String = w.chars().enumerate().flat_map(|(i, d)| (i > 0 && (w.len() - i) % 3 == 0).then_some(',').into_iter().chain([d])).collect();
    format!("{}${whole}{}", if x < 0.0 && c > 0 { "−" } else { "" }, if c % 100 == 0 { String::new() } else { format!(".{:02}", c % 100) })
}
pub fn cents(p: f64) -> String { let x = (p * 10000.0).round() / 100.0; format!("{x}¢") }
/// One side of one market.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Target { pub cat: String, pub league: String, pub event: String, pub slug: String, pub title: String, pub pick: String, pub long: bool, pub start: i64, pub rate: f64, pub tick: f64, pub game: bool }
impl Target {
    /// "Hornets" says enough by itself, "Yes" doesn't: BTC Up or Down Daily: Yes
    pub fn full(&self) -> String { match self.pick.as_str() { "Yes" | "No" => format!("{}{} {}", self.title, if self.title.ends_with('?') { "" } else { ":" }, self.pick), _ => self.pick.clone() } }
    pub fn new(e: &Event, l: &Line, long: bool) -> Self {
        let side = if long { &l.long } else { &l.short };
        let pick = if e.game || l.name.is_empty() || e.lines.len() == 1 { side.name.clone() } else { format!("{}: {}", l.name, side.name) };
        Target { cat: e.cat.into(), league: e.league.clone(), event: e.id.clone(), slug: l.slug.clone(), title: e.title.clone(), pick, long, start: e.start, rate: l.fee * FEE / LISTED, tick: l.tick, game: e.game }
    }
}

/// Now, and how fast time runs. Only the rehearsal runs it faster.
#[derive(Clone, Copy, Debug)]
pub struct Clock { pub now: i64, pub pace: f64 }
impl Clock {
    pub fn after(self, secs: f64) -> i64 { self.now + (secs * 1000.0 * self.pace) as i64 }
    pub fn past(self, at: i64, secs: f64) -> bool { self.now - at >= (secs * 1000.0 * self.pace) as i64 }
}
/// Seconds a press of the button counts. After that, nothing more is sent because of it.
const PRESS: f64 = 60.0;
/// Seconds to wait before trying again, longer each time.
fn wait(tries: u32) -> f64 { f64::from(1 << tries.min(4)) }

/* ---------- what the customer allows ---------- */
/// Checked right before everything we send, whoever asked for it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Limits { /* most at risk at once, in bets and orders */ pub risk: f64, /* most on one order */ pub order: f64, /* most to lose in a day before nothing new is bought */ pub day: f64 }
impl Default for Limits { fn default() -> Self { Limits { risk: 100.0, order: 25.0, day: 50.0 } } }
impl Limits {
    pub fn check(self) -> Res<Self> {
        if ![self.risk, self.order, self.day].iter().all(|x| (1.0..=100_000.0).contains(x)) { return Err("Each limit goes from $1 to $100,000.".into()) }
        if self.order > self.risk { return Err("One order can’t be more than everything you can have at risk.".into()) }
        let c = |x: f64| (x * 100.0 + 1e-6).floor() / 100.0;
        Ok(Limits { risk: c(self.risk), order: c(self.order), day: c(self.day) })
    }
    /// Does anything go up?
    pub fn above(self, old: Option<Limits>) -> bool { old.is_none_or(|o| self.risk > o.risk || self.order > o.order || self.day > o.day) }
}

/* ---------- one order ---------- */
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum How { /* take what's for sale, drop the rest */ Now, /* wait at one price */ Line, /* wait, and let a maker choose the price */ Smart }
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Got { pub shares: f64, /* without the fee */ pub usd: f64, pub fee: f64 }
/// One order at the exchange. A smart order is several of these, one after the other, never two at once.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Part { pub send: Send, /* first and last time it was sent */ pub at: i64, pub last: i64, pub sent: u32, /* their name for it. Empty: the answer never came */ pub id: String, /* they gave it a name, and then didn't know it */ pub lost: bool, pub got: Got, /* shares of this side there before it */ pub had: f64 }
/// What a customer asked for, and agreed to on the confirmation: this many shares, and never a worse price.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Order {
    pub id: String, #[serde(flatten)] pub to: Target, pub buy: bool, pub how: How, pub shares: f64, /* the most to pay for a share, or the least to take */ pub price: f64,
    pub at: i64, /* leaves the line by itself */ pub ends: i64, /* nothing is sent after this */ fresh: i64,
    pub got: Got, /* what the shares it sold had cost */ basis: f64,
    pub part: Option<Part>, /* parts so far */ n: u32, /* choices made by a program, not by a person */ pub moves: u32, /* refusals in a row */ no: u32,
    /// The price a smart order wants next.
    goal: Option<f64>,
    /// Everyone else waiting at our price or a better one. Some of them are behind us.
    pub ahead: Option<f64>, /* time to look at the line */ book: bool, /* send the same thing again */ again: bool,
    /// Why it has to leave, and when we last asked them to take it out.
    pub quit: Option<String>, out: i64,
    /// Why its maker gave no price the last time. The order stays where it is.
    #[serde(default)] pub trouble: Option<String>,
    /// The prices it waited at, one after the other.
    #[serde(default)] pub trail: Vec<f64>,
    /// What a share would have cost right away when they asked, fee included.
    #[serde(default)] pub instead: f64,
    /// Which agent asked for it, and what it said about why. Empty when a person did.
    #[serde(default)] pub by: String, #[serde(default)] pub why: String,
    next: i64, tries: u32, pub end: Option<i64>, /* how it ended */ pub note: String,
}
pub fn fee(rate: f64, p: f64) -> f64 { rate * p * (1.0 - p) }
/// Up to the next cent, which is the most a rounded fee can be.
fn up(x: f64) -> f64 { (x * 100.0 - 1e-6).ceil().max(0.0) / 100.0 }
/// Down to a price this market has.
fn step(p: f64, tick: f64) -> f64 { ((p / tick + 1e-6).floor() * tick * 1e6).round() / 1e6 }
/// 60, or 60.97
pub fn count(x: f64) -> String { money(x).replace('$', "") }

impl Order {
    fn new(id: String, to: Target, buy: bool, how: How, shares: f64, price: f64, ends: i64, c: Clock) -> Order {
        Order { id, to, buy, how, shares, price, at: c.now, ends, fresh: 0, got: Got::default(), basis: 0.0, part: None, n: 0, moves: 0, no: 0, goal: None, ahead: None, book: false, again: false, quit: None, out: 0, trouble: None, trail: vec![], instead: 0.0, by: String::new(), why: String::new(), next: c.now, tries: 0, end: None, note: String::new() }
    }
    /// Sized so that no more than `usd` can leave the account, fee included.
    pub fn buy(id: String, to: Target, how: How, usd: f64, price: Option<f64>, early: u32, v: &View, c: Clock) -> Res<Order> {
        if !(1.0..=100_000.0).contains(&usd) { return Err("Bet at least $1.".into()) }
        let Some(ask) = v.sell.first().map(|x| x.0).filter(|_| v.open) else { return Err("Nobody is selling right now, so there’s no fair price to go by. Try again in a moment.".into()) };
        if how == How::Now {
            // Enough to buy it all as things are now, and one step more, so that a small move doesn't leave them with nothing.
            let (mut left, mut worst) = (usd, ask);
            for &(p, q) in &v.sell { worst = p; left -= q * (p + fee(to.rate, p)); if left <= 0.0 { break } }
            let p = (worst + to.tick).min(ask + 0.02).min(0.99);
            // The cent is for the rounding of the fee.
            let n = (usd - 0.01) / (p + fee(to.rate, p));
            return Ok(Order::new(id, to, true, how, n, p, 0, c))
        }
        if !to.game || c.now >= to.start { return Err("Orders wait in line only for games, and only before the start.".into()) }
        let ends = to.start - early as i64 * 60_000;
        if c.now + 60_000 >= ends { return Err("It starts too soon to wait in line. Buy now, or pick a later finish.".into()) }
        if price.is_some_and(|p| !(0.01 - EPS..=0.99 + EPS).contains(&p)) { return Err("Prices go from 1¢ to 99¢.".into()) }
        let bid = v.buy.first().map(|x| x.0);
        let p = if how == How::Smart {
            price.unwrap_or(ask)
        } else {
            let p = price.or(bid).ok_or("Nobody is buying right now, so there’s no line to join. Choose your own price.")?;
            if p >= ask - EPS { return Err(format!("Someone already sells at {}. Buy now, or wait at a lower price.", cents(ask))) }
            p
        };
        let instead = ask + fee(to.rate, ask);
        Ok(Order { instead, ..Order::new(id, to, true, how, usd / p, p, ends, c) })
    }
    /// Sell to whoever is buying, down to 5¢ under the best of them.
    pub fn sell(id: String, b: &Bet, v: &View, c: Clock) -> Res<Order> {
        let best = v.buy.first().map(|x| x.0).filter(|_| v.open).ok_or("Nobody is buying right now, so there’s nobody to sell to. Try again in a moment.")?;
        Ok(Order::new(id, b.to.clone(), false, How::Now, b.shares, (best - 0.05).max(0.01), 0, c))
    }
    pub fn left(&self) -> f64 { (self.shares - self.got.shares).max(0.0) }
    pub fn waits(&self) -> bool { self.how != How::Now }
    /// The most that can still leave the account because of it, fee included. Waiting in line has no fee.
    pub fn most(&self) -> f64 {
        if !self.buy || self.end.is_some() { return 0.0 }
        self.left() * self.price + if self.waits() { 0.0 } else { up(self.left() * fee(self.to.rate, self.price)) }
    }
    /// What to send next, before it's put on the market's own steps. Its name comes later.
    pub fn send(&self) -> Send { Send { key: String::new(), slug: self.to.slug.clone(), long: self.to.long, buy: self.buy, shares: self.left(), price: self.goal.unwrap_or(self.price), life: if self.waits() { Life::Until(self.ends) } else { Life::Now }, human: self.moves == 0 } }
    /// Sent, and we don't know yet whether it got there.
    pub fn checking(&self) -> bool { self.part.as_ref().is_some_and(|p| p.id.is_empty() || p.lost) }
    fn wanted(&self, c: Clock) -> bool { self.quit.is_none() && c.now < self.fresh && (!self.waits() || c.now < self.ends) }
}

/* ---------- the account ---------- */
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Bet { #[serde(flatten)] pub to: Target, pub shares: f64, /* fees included */ pub cost: f64, pub at: i64, /* since when they show fewer shares than this */ low: Option<i64>, /* practice only */ #[serde(default)] pub tale: Tale }
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default)]
pub struct Day { /* New York's */ pub n: i64, /* below zero when losing */ pub won: f64, /* the limit was reached */ pub hit: bool }
/// What waiting in line did, over every order that has ended.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Waited { /* shares they wanted */ pub asked: f64, pub got: f64, /* paid less than right away, on the shares that came */ pub saved: f64 }
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Real {
    /// Made-up money: the account is on this computer, and nothing reaches the exchange.
    #[serde(default)] pub practice: bool, #[serde(default)] pub waited: Waited, /* practice only */ #[serde(default)] pub history: History,
    /// Where the customer says they are, like NY. Nothing is bought without one.
    #[serde(default)] pub state: String,
    /// Which key in the vault is theirs. Never the key itself. Empty: not connected.
    pub key: String, pub on: bool, /* the key stopped working */ pub bad: bool, /* disconnecting */ pub bye: bool, pub limits: Option<Limits>,
    /// What the exchange last said, and when. `fails`: how many times in a row it didn't answer since.
    pub seen: Option<Whole>, pub at: i64, due: i64, pub fails: u32,
    pub orders: Vec<Order>, /* bought from here */ pub bets: Vec<Bet>, /* bought somewhere else. Shown, never touched */ pub theirs: Vec<Held>,
    /// The long side's price in every market where something is held.
    pub marks: BTreeMap<String, f64>, /* a market where their count of our shares doesn't match ours, and since when to look for the reason */ odd: Option<(String, i64)>, pub day: Day, pub log: Vec<Note>, /* short sentences for wherever they are */ #[serde(skip)] pub news: Vec<String>,
}
/// One thing to do at the exchange. Each one has its function to come back with the answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Todo {
    /// Put it on the market's steps, ask `sending`, write the account to disk, send it, and come back to `answered`.
    Place(String, Send),
    /// `looked`
    Look(String, String, Send),
    /// Its answer never came. Look at the orders in line, the trades since then and the whole account, then `found`.
    Find(String, Send, i64),
    /// `canceled`
    Cancel(String, String, String),
    /// `planned`, with the market as it is now.
    Plan(String),
    /// `gone`, with the trades in that market since then.
    Trace(String, i64),
    /// `saw`, or `unseen`
    Whole,
}
const BUSY: &str = "It couldn’t go in right away, so we dropped it.";
const TIME: &str = "Its time in line was up.";
const LOST: &str = "It never got to Polymarket.";
const NO: &str = "The exchange refused it.";

/// What a share is worth now: the last trade, kept between what buyers offer and sellers want.
pub fn fair(b: &Book) -> Option<f64> { let (lo, hi) = (b.bids.first().map_or(0.0, |x| x.0), b.asks.first().map_or(1.0, |x| x.0)); b.last.or(b.mid()).map(|p| p.min(hi).max(lo)) }

impl Real {
    pub fn new(key: String) -> Real { Real { practice: false, waited: Waited::default(), history: History::default(), key, state: String::new(), on: false, bad: false, bye: false, limits: None, seen: None, at: 0, due: 0, fails: 0, orders: vec![], bets: vec![], theirs: vec![], marks: BTreeMap::new(), odd: None, day: Day::default(), log: vec![], news: vec![] } }
    /// An account to practice with: on from the start, and with limits, because those are worth practicing too.
    pub fn practice(cash: f64, c: Clock) -> Real { Real { practice: true, on: true, limits: Some(Limits { risk: 5000.0, order: 500.0, day: 2500.0 }), seen: Some(Whole { cash, ..Whole::default() }), at: c.now, history: History::new(c.now, cash), ..Real::new("practice".into()) } }
    /// A practice account from before there was a history gets one that starts now, with what its file still knows.
    pub fn mend(&mut self, start: f64, c: Clock) {
        if !self.history.old() { return }
        let first = self.orders.iter().map(|o| o.at).min().unwrap_or(c.now).min(c.now);
        self.history = History { before: (!self.orders.is_empty()).then_some(c.now), fees: self.orders.iter().map(|o| o.got.fee).sum(), ..History::new(first, start) };
        for b in &mut self.bets { b.tale = Tale { shares: b.shares, spent: b.cost, fee: self.orders.iter().filter(|o| o.buy && o.end.is_none_or(|t| t >= b.at) && o.to.slug == b.to.slug && o.to.long == b.to.long).map(|o| o.got.fee).sum(), ..Tale::default() } }
        if let Some(w) = self.worth() { self.history.worth(w, c) }
    }
    /// A bet that's over goes to the history.
    fn close(&mut self, mut b: Bet, paid: Option<f64>, c: Clock) { b.tale.kick.end(&b.to, paid, c); if self.practice { self.history.end(Past { cat: b.to.cat, event: b.to.event, slug: b.to.slug, title: b.to.title, pick: b.to.pick, at: b.at, end: c.now, paid, tale: b.tale }) } }
    /// Why a new bet in this category can't be made from where they are. Practice money can go anywhere.
    pub fn refuse(&self, cat: &str) -> Option<String> { if self.practice { None } else { states::refuse(&self.state, cat) } }
    /// Everything there, with bets at what they're worth now.
    pub fn worth(&self) -> Option<f64> { let w = self.seen.as_ref()?; Some(w.cash + w.tied + self.bets.iter().map(|b| b.shares * self.price(&b.to.slug, b.to.long).unwrap_or(b.cost / b.shares)).sum::<f64>()) }
    fn say(&mut self, c: Clock, text: String) { self.log.insert(0, Note { at: c.now, text }); self.log.truncate(200) }
    pub fn warn(&mut self, text: &str, c: Clock) { self.say(c, text.into()) }
    /// In full here, and in one short sentence wherever they are, which says what money it is.
    fn tell(&mut self, c: Clock, short: String, text: String) { self.news.push(format!("{}: {short}", if self.practice { "Practice" } else { "Real money" })); self.say(c, text) }
    fn index(&self, id: &str) -> Option<usize> { self.orders.iter().position(|o| o.id == id && o.end.is_none()) }
    pub fn active(&self) -> impl Iterator<Item = &Order> { self.orders.iter().filter(|o| o.end.is_none()) }
    pub fn bet(&self, slug: &str, long: bool) -> Option<&Bet> { self.bets.iter().find(|b| b.to.slug == slug && b.to.long == long) }
    /// Shares of one side the exchange shows.
    /// Do the last look and our own bets say the same? After a crash, shares can be paid for and there before we hear of it.
    fn same(&self) -> bool { self.bets.iter().all(|b| (self.there(&b.to.slug, b.to.long) - b.shares).abs() < EPS) && self.seen.iter().flat_map(|w| &w.held).all(|h| self.bets.iter().any(|b| b.to.slug == h.of.slug && b.to.long == h.of.long)) }
    fn there(&self, slug: &str, long: bool) -> f64 { self.seen.iter().flat_map(|w| &w.held).filter(|h| h.of.slug == slug && h.of.long == long).map(|h| h.of.shares).sum() }
    fn other(&self, slug: &str, long: bool) -> f64 { self.theirs.iter().filter(|h| h.slug == slug && h.long == long).map(|h| h.shares).sum() }
    pub fn price(&self, slug: &str, long: bool) -> Option<f64> { self.marks.get(slug).map(|p| if long { *p } else { 1.0 - p }) }
    /// Everything of ours that can still be lost: bets, orders in line, and in full whatever we aren't sure about.
    pub fn risk(&self) -> f64 { self.bets.iter().map(|b| b.cost).sum::<f64>() + self.orders.iter().map(Order::most).sum::<f64>() }
    pub fn lost(&self) -> f64 { (-self.day.won).max(0.0) }
    fn today(&self, c: Clock) -> bool { self.day.n == tempo::et(c.now).n }

    /// May this go in right now? Asked for the confirmation, when it's pressed, and again right before anything is sent.
    pub fn allow(&self, o: &Order) -> Res<()> {
        if self.key.is_empty() || self.bye { return Err("Connect your Polymarket account first.".into()) }
        if self.bad { return Err("Your Polymarket key stopped working. Connect a new one first.".into()) }
        if let Some(x) = self.active().find(|x| x.id != o.id && x.to.slug == o.to.slug) {
            return Err(if x.checking() { "We’re still finding out what happened to your last order in this market. Nothing else can happen here until we know." } else { "You already have an order in this market. Take it out, or let it finish first." }.into())
        }
        if !o.buy {
            if self.bet(&o.to.slug, o.to.long).is_none_or(|b| o.left() > b.shares + EPS) { return Err("You don’t have that many shares anymore.".into()) }
            let free: f64 = self.seen.iter().flat_map(|w| &w.held).filter(|h| h.of.slug == o.to.slug && h.of.long == o.to.long).map(|h| h.free).sum();
            return if o.left() <= free + EPS { Ok(()) } else { Err(format!("Polymarket shows {} shares you can sell right now. If an order of yours is already selling the rest, take it out there first.", count(free))) }
        }
        if !self.on { return Err(if self.practice { "Betting is off. Turn it on first." } else { "Real money is off. Turn it on first." }.into()) }
        if let Some(why) = self.refuse(&o.to.cat) { return Err(why) }
        let l = self.limits.ok_or("Choose your limits first.")?;
        if self.there(&o.to.slug, !o.to.long) > EPS { return Err("You own the other side of this market. Buying this one would sell that one first, so cash that one out instead.".into()) }
        let (most, lost) = (o.most(), self.lost());
        let at_most = |x: f64| if x >= 1.0 { format!("so a new order can cost {} at most.", money(x)) } else { "so nothing new fits.".into() };
        if self.day.hit || lost >= l.day { return Err(format!("You’re down {} today and your limit is {}, so nothing new until tomorrow.", money(lost), money(l.day))) }
        if o.got.usd + o.got.fee + most > l.order + 1e-6 { return Err(format!("This can cost {}, and your limit for one order is {}.", money(o.got.usd + o.got.fee + most), money(l.order))) }
        let risk = self.risk() - self.orders.iter().filter(|x| x.id == o.id).map(Order::most).sum::<f64>();
        if risk + most > l.risk + 1e-6 { return Err(format!("You have {} at risk and your limit is {}, {}", money(risk), money(l.risk), at_most(l.risk - risk))) }
        if lost + most > l.day + 1e-6 { return Err(format!("You’re down {} today and your limit is {}, {}", money(lost), money(l.day), at_most(l.day - lost))) }
        Ok(())
    }
    /// Take an order they just confirmed. Nothing is sent yet.
    pub fn add(&mut self, mut o: Order, c: Clock) -> Res<()> {
        self.allow(&o)?;
        (o.at, o.next, o.fresh) = (c.now, c.now, c.after(if o.waits() { PRESS } else { PRESS / 2.0 }));
        if let Some(w) = self.seen.as_ref().filter(|w| o.most() > w.cash + 1e-6) { return Err(format!("You have {} free{}, and this can cost {}.", money(w.cash), if self.practice { "" } else { " at Polymarket" }, money(o.most()))) }
        self.orders.insert(0, o);
        let mut done = 0;
        self.orders.retain(|o| o.end.is_none() || { done += 1; done <= 50 });
        Ok(())
    }
    pub fn set_limits(&mut self, l: Limits, c: Clock) {
        self.limits = Some(l);
        self.say(c, format!("You set your limits: {} at risk, {} on one order, {} in a day.", money(l.risk), money(l.order), money(l.day)));
        // What's waiting and doesn't fit anymore leaves, newest first.
        let ids: Vec<(String, f64)> = self.active().filter(|o| o.buy).map(|o| (o.id.clone(), o.most() + o.got.usd + o.got.fee)).collect();
        let mut risk = self.risk();
        for (id, all) in ids { if risk > l.risk + 1e-6 || all > l.order + 1e-6 { risk -= self.orders.iter().filter(|o| o.id == id).map(Order::most).sum::<f64>(); self.leave(&id, "It didn’t fit your new limits.", c); } }
        self.judge(c);
    }
    /// They moved, or a state changed its rules: what isn't allowed anymore leaves the line.
    pub fn moved(&mut self, state: Option<&str>, c: Clock) {
        if let Some(s) = state.filter(|s| *s != self.state) { self.state = s.into(); self.say(c, format!("You said you’re in {}.", states::name(s).unwrap_or(s))) }
        let l: Vec<(String, String)> = self.active().filter(|o| o.buy && o.quit.is_none()).filter_map(|o| Some((o.id.clone(), self.refuse(&o.to.cat)?))).collect();
        for (id, why) in l { self.leave(&id, &why, c); }
    }
    /// Turned on by the customer. Still, every single order needs their yes.
    pub fn begin(&mut self, c: Clock) -> Res<()> {
        if self.key.is_empty() || self.bad || self.bye { return Err("Connect your Polymarket account first.".into()) }
        self.limits.ok_or("Choose your limits first.")?;
        if !std::mem::replace(&mut self.on, true) { self.say(c, if self.practice { "You turned betting on." } else { "You turned real money on." }.into()) }
        Ok(())
    }
    /// Ask one order to leave. It's only over when the exchange says so.
    pub fn leave(&mut self, id: &str, why: &str, c: Clock) -> bool {
        let Some(i) = self.index(id) else { return false };
        let o = &mut self.orders[i];
        if o.quit.is_none() { (o.quit, o.next, o.out) = (Some(why.into()), c.now, 0) }
        true
    }
    /// Nothing new, and everything that could still buy something leaves. Returns how many orders that is.
    pub fn stop(&mut self, why: &str, c: Clock) -> usize {
        if std::mem::replace(&mut self.on, false) { self.say(c, format!("{} is off. {why}", if self.practice { "Betting" } else { "Real money" })) }
        let l: Vec<String> = self.active().filter(|o| o.buy).map(|o| o.id.clone()).collect();
        for id in &l { self.leave(id, why, c); }
        l.len()
    }
    /// A key that works. Bets, limits and today's result stay, so connecting again doesn't start the day over.
    pub fn connect(&mut self, key: String, c: Clock) { (self.key, self.on, self.bad, self.bye, self.due, self.fails) = (key, false, false, false, c.now, 0); for o in &mut self.orders { o.next = 0 } self.say(c, "You connected your Polymarket account.".into()) }
    /// The key is deleted once nothing of ours is left in line, or when it's no use anymore.
    pub fn forget(&mut self, c: Clock) -> bool {
        if !self.bye || self.key.is_empty() || (!self.bad && self.active().next().is_some()) { return false }
        (self.key, self.on, self.bye, self.seen, self.theirs) = (String::new(), false, false, None, vec![]);
        self.say(c, "You disconnected your Polymarket account, and we deleted your key.".into());
        true
    }

    /// The clock went back, because it was wrong before. Nothing of ours is ever planned more than a minute ahead, so what's further away would wait for hours, or for years.
    pub fn rewind(&mut self, c: Clock) {
        let far = c.after(PRESS) + 60_000;
        for o in self.orders.iter_mut().filter(|o| o.end.is_none()) {
            if o.next > far { o.next = c.now }
            if o.fresh > far { o.fresh = c.now }
            if o.out > far { o.out = 0 }
            if let Some(p) = &mut o.part && p.last > far { p.last = c.now }
        }
        if self.at > far { self.at = 0 }
        if self.due > far && self.due != i64::MAX { self.due = c.now }
    }

    /* ---------- what to do now ---------- */
    /// `watched`: is someone looking at the page?
    pub fn next(&mut self, c: Clock, watched: bool) -> Option<Todo> {
        if self.key.is_empty() { return None }
        let can_look = self.due <= c.now || self.due == i64::MAX;
        // Taking orders out goes before everything else.
        let mut l: Vec<usize> = (0..self.orders.len()).filter(|i| self.orders[*i].end.is_none() && self.orders[*i].next <= c.now).collect();
        l.sort_by_key(|i| (self.orders[*i].quit.is_none(), self.orders[*i].next));
        for i in l {
            // They take it out by themselves when its time is up. If they don't, we ask.
            let o = &mut self.orders[i];
            if o.part.is_some() && o.waits() && o.quit.is_none() && c.past(o.ends, 3.0) { o.quit = Some(TIME.into()) }
            let (today, o) = (self.today(c), &self.orders[i]);
            let (id, wanted) = (o.id.clone(), o.wanted(c));
            match &o.part {
                None if !wanted => { let why = o.quit.clone().unwrap_or(if o.waits() && c.now >= o.ends { TIME } else { BUSY }.into()); self.finish(i, &why, c) }
                // The day's limit counts from today's first look at the account.
                None if !today => if can_look { return Some(Todo::Whole) },
                None if o.how == How::Smart && o.goal.is_none() => return Some(Todo::Plan(id)),
                None => return Some(Todo::Place(id, o.send())),
                Some(p) if p.id.is_empty() || p.lost => return Some(if o.again && wanted { Todo::Place(id, p.send.clone()) } else { Todo::Find(id, p.send.clone(), p.at - 2000) }),
                Some(p) if (o.quit.is_some() || o.goal.is_some()) && c.past(o.out, 3.0) => return Some(Todo::Cancel(id, p.id.clone(), p.send.slug.clone())),
                Some(_) if o.book && o.quit.is_none() && o.goal.is_none() => return Some(Todo::Plan(id)),
                Some(p) => return Some(Todo::Look(id, p.id.clone(), p.send.clone())),
            }
        }
        if can_look && let Some((slug, since)) = &self.odd { return Some(Todo::Trace(slug.clone(), *since)) }
        self.stale(c, watched).then_some(Todo::Whole)
    }
    /// Time to look at the whole account again?
    fn stale(&self, c: Clock, watched: bool) -> bool {
        let ours = !self.bets.is_empty() || self.active().next().is_some();
        let every = if watched { 10.0 } else if ours { 60.0 } else { f64::INFINITY };
        let day = !self.today(c) && (ours || watched || (self.on && !self.theirs.is_empty()));
        self.due <= c.now || (self.due == i64::MAX && (day || c.past(self.at, every)))
    }
    /// Is there anything to do?
    pub fn due(&self, c: Clock, watched: bool) -> bool { !self.key.is_empty() && (self.bye || self.active().any(|o| o.next <= c.now) || (self.odd.is_some() && self.due <= c.now) || self.stale(c, watched)) }

    /* ---------- sending ---------- */
    /// Write down exactly what's about to go. None: it can't go anymore, and nothing may be sent.
    /// This is the last check before money moves, and nothing gets around it.
    pub fn sending(&mut self, id: &str, s: Send, c: Clock) -> Option<Send> {
        let i = self.index(id)?;
        let o = &self.orders[i];
        let allowed = self.allow(o);
        let had = self.other(&s.slug, s.long) + self.bet(&s.slug, s.long).map_or(0.0, |b| b.shares);
        let (wanted, o) = (o.wanted(c), &mut self.orders[i]);
        if let Some(p) = &mut o.part {
            // The same thing again, under the same name. If it can't go, the first try still has to be found.
            // A number read back from disk can differ in its last digit.
            let near = |a: f64, b: f64| (a - b).abs() < EPS;
            let same = std::mem::take(&mut o.again) && p.id.is_empty() && near(p.send.shares, s.shares) && near(p.send.price, s.price) && Send { shares: s.shares, price: s.price, ..p.send.clone() } == s;
            if let Err(w) = allowed { o.quit.get_or_insert(w); }
            if !same || !wanted || o.quit.is_some() { return None }
            (p.sent, p.last) = (p.sent + 1, c.now);
            return Some(p.send.clone())
        }
        if !wanted { return None }
        if let Err(w) = allowed { self.finish(i, &w, c); return None }
        let right = s.slug == o.to.slug && s.long == o.to.long && s.buy == o.buy && s.shares > 0.0 && s.shares <= o.left() + EPS && (if o.buy { s.price <= o.price + EPS } else { s.price >= o.price - EPS }) && s.life == o.send().life;
        if !right { self.finish(i, "Something didn’t add up, so nothing was sent.", c); return None }
        o.n += 1;
        // The time is part of the name because some exchanges sign it: sent again after a restart, it has to be the very same order.
        let s = Send { key: format!("wc-{}-{}-{}", o.id, o.n, c.now), ..s };
        o.part = Some(Part { send: s.clone(), at: c.now, last: c.now, sent: 1, id: String::new(), lost: false, got: Got::default(), had });
        (o.goal, o.ahead, o.book, o.next) = (None, None, false, c.after(2.0));
        if o.waits() { o.trail.push(s.price); if o.trail.len() > 12 { o.trail.remove(0); } }
        Some(s)
    }
    /// It couldn't be written to disk, so it never left.
    pub fn unsent(&mut self, id: &str, c: Clock) {
        let Some(i) = self.index(id) else { return };
        match &mut self.orders[i].part { Some(p) if p.sent > 1 => { p.sent -= 1; self.orders[i].next = c.after(5.0) } _ => self.finish(i, "We couldn’t write it down safely, so nothing was sent.", c) }
    }
    pub fn answered(&mut self, id: &str, r: Said<Seen>, c: Clock) {
        let Some(i) = self.index(id) else { return };
        let o = &mut self.orders[i];
        let once = o.part.as_ref().is_none_or(|p| p.sent <= 1 && p.id.is_empty());
        // A no is only the whole story when it was sent once. Otherwise the first try can still be on its way, and nothing says this no would stop it.
        // So nothing more is sent, and it stays in doubt until that try can't get in anymore.
        if !once && let Ok(Seen { state: Where::Refused(w), .. }) | Err(Oops::No(w)) = &r {
            o.quit.get_or_insert(format!("{NO} {w}"));
            o.next = c.after(2.0);
            return
        }
        match r {
            Ok(s) => self.apply(i, s, c),
            Err(Oops::Key) => { if once { self.finish(i, "Your key stopped working.", c) } else { o.next = c.after(60.0) } self.broke(c) }
            Err(Oops::No(w)) => self.over(i, Some(w), c),
            Err(Oops::Later) if once => { o.part = None; o.next = c.after(wait(o.tries)); o.tries += 1 }
            Err(_) => o.next = c.after(2.0),
        }
    }

    /* ---------- what they say about an order ---------- */
    /// Their numbers for one order. What was bought only ever goes up, and an ending is an ending.
    fn apply(&mut self, i: usize, mut s: Seen, c: Clock) {
        let o = &mut self.orders[i];
        let Some(p) = &mut o.part else { return };
        if !s.id.is_empty() { p.id = std::mem::take(&mut s.id) }
        // Their fee can come a moment after the trade. Until it does, count what it should be, and look again a few times.
        if s.fee <= 0.0 && s.filled > EPS && p.send.life == Life::Now {
            s.fee = (s.filled * fee(o.to.rate, s.usd / s.filled) * 100.0).round() / 100.0;
            if s.fee > 0.0 && o.tries < 3 && !p.id.is_empty() { s.state = Where::Waiting }
        }
        p.lost = false;
        if s.filled >= p.got.shares - EPS {
            let d = Got { shares: s.filled - p.got.shares, usd: s.usd - p.got.usd, fee: s.fee - p.got.fee };
            p.got = Got { shares: s.filled, usd: s.usd, fee: s.fee };
            self.fill(i, d, c);
        }
        match s.state {
            Where::Filled | Where::Over => self.over(i, None, c),
            Where::Refused(w) => self.over(i, Some(w), c),
            Where::Sending | Where::Waiting => {
                let o = &mut self.orders[i];
                let calm = o.waits() && o.quit.is_none() && o.goal.is_none();
                if calm { (o.tries, o.no) = (0, 0) } else { o.tries += 1 }
                // Our place is counted from a line that already has us in it, so not from one read just before.
                (o.book, o.next) = (calm, if calm { if o.ahead.is_none() { c.after(3.0) } else { c.now } } else { c.after(wait(o.tries - 1).min(8.0)) });
            }
        }
    }
    fn fill(&mut self, i: usize, d: Got, c: Clock) {
        if d.shares.abs() < EPS && d.usd.abs() + d.fee.abs() < 1e-9 { return }
        let o = &mut self.orders[i];
        (o.got.shares, o.got.usd, o.got.fee) = (o.got.shares + d.shares, o.got.usd + d.usd, o.got.fee + d.fee);
        let (to, first) = (o.to.clone(), o.waits() && o.got.shares - d.shares < EPS && o.left() > EPS);
        let paid = if d.shares > EPS { d.usd / d.shares } else { o.price };
        let mark = *self.marks.entry(to.slug.clone()).or_insert(if to.long { paid } else { 1.0 - paid });
        let worth = d.shares * if to.long { mark } else { 1.0 - mark };
        let k = self.bets.iter().position(|b| b.to.slug == to.slug && b.to.long == to.long);
        // The first shares of an order bring the reason for it.
        let (by, why) = if self.orders[i].got.shares - d.shares < EPS { (self.orders[i].by.clone(), self.orders[i].why.clone()) } else { Default::default() };
        let line = if self.orders[i].waits() { (d.shares, d.shares * self.orders[i].instead - d.usd - d.fee) } else { (0.0, 0.0) };
        self.history.fees += d.fee;
        if self.orders[i].buy {
            let k = k.unwrap_or_else(|| { self.bets.insert(0, Bet { to: to.clone(), shares: 0.0, cost: 0.0, at: c.now, low: None, tale: Tale::default() }); 0 });
            let b = &mut self.bets[k];
            (b.shares, b.cost) = (b.shares + d.shares, b.cost + d.usd + d.fee);
            let t = &mut b.tale;
            (t.shares, t.spent, t.fee, t.line, t.saved) = (t.shares + d.shares, t.spent + d.usd + d.fee, t.fee + d.fee, t.line + line.0, t.saved + line.1);
            t.say(&by, &why, false);
            t.kick.bought(&to, c);
            self.day.won += worth - d.usd - d.fee;
        } else {
            if let Some(b) = k.map(|k| &mut self.bets[k]) {
                let part = b.cost * (d.shares / b.shares).clamp(0.0, 1.0);
                (b.shares, b.cost) = (b.shares - d.shares, b.cost - part);
                self.orders[i].basis += part;
                (b.tale.back, b.tale.fee) = (b.tale.back + d.usd - d.fee, b.tale.fee + d.fee);
                b.tale.say(&by, &why, true);
            }
            if let Some(k) = k.filter(|k| self.bets[*k].shares <= EPS) { let b = self.bets.remove(k); self.close(b, None, c) }
            self.day.won += d.usd - d.fee - worth;
        }
        self.due = c.now;
        // Someone waiting hears about the first shares and about the end, not about every few in between.
        if self.orders[i].waits() && d.shares > EPS { let t = format!("ought {} shares of {} at {}", count(d.shares), to.full(), cents(paid)); if first { self.tell(c, format!("b{t}."), format!("B{t} in line.")) } else { self.say(c, format!("B{t} in line.")) } }
        self.judge(c);
    }
    /// They say this part is over. What comes next depends on why.
    fn over(&mut self, i: usize, no: Option<String>, c: Clock) {
        self.due = c.now;
        let o = &mut self.orders[i];
        (o.part, o.ahead, o.again, o.book, o.tries) = (None, None, false, false, 0);
        if o.left() < EPS { return self.finish(i, "", c) }
        if let Some(q) = o.quit.clone() { return self.finish(i, &q, c) }
        if let Some(w) = no {
            // The market can move while an order is on its way, so its maker chooses again, a few times.
            if o.how == How::Smart && o.no < 3 { (o.no, o.moves, o.goal, o.fresh, o.next) = (o.no + 1, o.moves + 1, None, c.after(PRESS), c.after(3.0)); return }
            return self.finish(i, &format!("{NO} {w}"), c)
        }
        // It left because we're moving it.
        if o.goal.is_some() { (o.moves, o.fresh, o.next) = (o.moves + 1, c.after(PRESS), c.now); return }
        let p = cents(o.price);
        let why = if o.waits() { if c.now >= o.ends - 2000 { TIME } else if self.practice { "The market ended." } else { "Polymarket took it out of the line. That happens when you cancel it there, when there isn’t enough money for it, or when they close for maintenance." }.into() } else if o.buy { format!("Nobody was selling {} at {p} or less.", if o.got.shares > EPS { "the rest" } else { "anymore" }) } else { format!("Nobody was buying {} at {p} or more.", if o.got.shares > EPS { "the rest" } else { "anymore" }) };
        self.finish(i, &why, c)
    }
    fn finish(&mut self, i: usize, why: &str, c: Clock) {
        let o = &mut self.orders[i];
        if o.instead > 0.0 { let w = &mut self.waited; (w.asked, w.got, w.saved) = (w.asked + o.shares, w.got + o.got.shares, w.saved + o.got.shares * o.instead - o.got.usd - o.got.fee) }
        (o.end, o.part, o.goal, o.again, o.book) = (Some(c.now), None, None, false, false);
        let (name, g, all) = (o.to.full(), o.got, o.left() < EPS);
        // They asked for it themselves, or a message about their limit already said so.
        let quiet = g.shares < EPS && o.quit.as_ref().is_some_and(|q| q != TIME && q != LOST && !q.starts_with(NO));
        // A better price can bring a hair more than we counted on.
        let n = if all { count(g.shares.max(o.shares)) } else { format!("{} of {}", count(g.shares), count(o.shares)) };
        let short = if g.shares > EPS { format!("{} {n} shares of {name} at {}.", if o.buy { "bought" } else { "sold" }, cents(g.usd / g.shares)) } else if why.starts_with(NO) { format!("the exchange refused your order for {name}.") } else { format!("your order for {name} ended without {} anything.", if o.buy { "buying" } else { "selling" }) };
        let made = g.usd - g.fee - o.basis;
        let mut t = match (o.buy, g.shares > EPS) {
            (true, true) => format!("Bought {n} shares of {name} at {}. That’s {}{}.", cents(g.usd / g.shares), money(g.usd + g.fee), if g.fee > 0.0 { " with the fee" } else { ", no fee" }),
            (false, true) => format!("Sold {n} shares of {name} at {}. You got {} after the fee, {}.", cents(g.usd / g.shares), money(g.usd - g.fee), if made.abs() < 0.005 { "the same as they cost".into() } else { format!("{} {} than they cost", money(made.abs()), if made < 0.0 { "less" } else { "more" }) }),
            (true, false) => format!("Didn’t buy {name}."),
            (false, false) => format!("Didn’t sell {name}."),
        };
        if !all && !why.is_empty() { t = format!("{t} {why}") }
        o.note = t.clone();
        if quiet { self.say(c, t) } else { self.tell(c, short, t) }
    }
    pub fn looked(&mut self, id: &str, r: Said<Seen>, c: Clock) {
        let Some(i) = self.index(id) else { return };
        let late = LATE;
        let o = &mut self.orders[i];
        match r {
            Ok(s) => self.apply(i, s, c),
            Err(Oops::Key) => { o.next = c.after(60.0); self.broke(c) }
            // Not known there, or not yet. After a while, find out from the rest of the account what became of it.
            Err(Oops::No(_)) => { if let Some(p) = &mut o.part { p.lost = c.past(p.last, late) } o.next = c.after(2.0) }
            Err(_) => { o.next = c.after(wait(o.tries)); o.tries += 1 }
        }
    }
    /// They heard us, or not. Either way, only looking at the order says whether it's out.
    pub fn canceled(&mut self, id: &str, r: Said<()>, c: Clock) {
        let Some(i) = self.index(id) else { return };
        let o = &mut self.orders[i];
        (o.out, o.next) = (c.now, c.now);
        if r == Err(Oops::Key) { o.next = c.after(60.0); self.broke(c) }
    }
    /// What we found about an order whose answer never came: the order itself, if it's in line, or the trades since it was sent. `saw` comes first.
    pub fn found(&mut self, id: &str, r: Said<(Option<Seen>, Vec<Trade>)>, c: Clock) {
        let Some(i) = self.index(id) else { return };
        let late = LATE;
        let o = &self.orders[i];
        let there = self.there(&o.to.slug, o.to.long);
        // Shares traded just before, by this order or another one. Their trades can be in this list too, and don't say which order they came from.
        let sent = o.part.as_ref().map_or((0, 0.0), |p| (p.at, p.got.shares));
        let before = o.got.shares - sent.1 + self.orders.iter().filter(|x| x.to.slug == o.to.slug && x.end.is_some_and(|e| e >= sent.0 - 10_000)).map(|x| x.got.shares).sum::<f64>();
        let o = &mut self.orders[i];
        let trades = match r {
            Ok((Some(s), _)) => return self.apply(i, s, c),
            Ok((None, t)) => t,
            Err(Oops::Key) => { o.next = c.after(60.0); return self.broke(c) }
            Err(_) => { o.next = c.after(wait(o.tries)); o.tries += 1; return }
        };
        let (wanted, Some(p)) = (o.wanted(c), &o.part) else { return };
        let (all, now) = (p.send.shares, p.send.life == Life::Now);
        // How many shares: only their count of what's held can say.
        let n = if p.send.buy { there - p.had } else { p.had - there }.clamp(0.0, all);
        // At what price: the newest trades that could be ours, and for the rest the worst price.
        let side = |t: &Trade| if p.send.long { t.price } else { 1.0 - t.price };
        let (mut told, mut left, mut usd) = (0.0, n, 0.0);
        for t in trades.iter().filter(|t| !t.void && t.taker == now && t.at >= p.at - 2000 && if p.send.buy { side(t) <= p.send.price + EPS } else { side(t) >= p.send.price - EPS }) {
            let x = t.shares.min(left);
            (told, left, usd) = (told + t.shares, left - x, usd + x * side(t));
        }
        (told, usd) = (told - before, usd + left * p.send.price);
        // Trades and count tell the same story: it went through, and an order for right now is over. Otherwise wait until it can't get in anymore,
        // and longer if there are trades but nothing more is held.
        let (some, sure) = (n > EPS, c.past(p.last, late));
        if (some && told > n - 0.005 && c.past(p.last, 6.0) && (now || n > all - 0.005)) || (sure && (some || told < EPS)) || c.past(p.last, 4.0 * late) {
            let n = n.max(p.got.shares);
            let fee = if now && n > EPS { up(n * fee(o.to.rate, usd / n)) } else { 0.0 };
            if n < EPS && o.quit.is_none() { o.quit = Some(LOST.into()) }
            return self.apply(i, Seen { id: String::new(), state: Where::Over, filled: n, usd, fee }, c)
        }
        o.again = !some && told < EPS && p.id.is_empty() && wanted && c.past(p.last, 6.0);
        o.next = if o.again { c.now } else { c.after(2.0) };
    }

    /* ---------- waiting in line ---------- */
    /// Its maker didn't say a price we can use, or does again. Said once, not every few seconds.
    pub fn trouble(&mut self, id: &str, why: Option<String>, c: Clock) {
        let Some(i) = self.index(id) else { return };
        let (new, name, waits) = (why.is_some() && self.orders[i].trouble.is_none(), self.orders[i].to.full(), self.orders[i].part.is_some());
        if new && waits && let Some(w) = &why { self.say(c, format!("Your maker gave no price for {name}: {w}. The order stays where it is.")) }
        self.orders[i].trouble = why;
    }
    /// The market around an order that waits: `v` is the side it buys without our own order in it, if we could get it. `advice` is the price its maker would wait at.
    /// Whatever it says, an order never goes over the price the customer agreed to.
    pub fn planned(&mut self, id: &str, v: Option<&View>, advice: Option<f64>, c: Clock) {
        let Some(i) = self.index(id) else { return };
        let o = &mut self.orders[i];
        o.book = false;
        let Some((v, ask)) = v.filter(|v| v.open).and_then(|v| Some((v, v.sell.first()?.0))) else { o.next = c.after(5.0); return };
        let advice = advice.filter(|p| o.how == How::Smart && (0.01 - EPS..=0.99 + EPS).contains(p)).map(|p| step(p.min(o.price).min(ask - o.to.tick), o.to.tick)).filter(|p| *p > EPS);
        let Some(at) = o.part.as_ref().map(|p| p.send.price) else {
            match advice { Some(p) => (o.goal, o.next) = (Some(p), c.now), None => { let why = o.trouble.as_ref().map_or("Your maker didn’t give a price, so nothing was sent.".into(), |w| format!("Your maker gave no price: {w}. Nothing was sent.")); self.finish(i, &why, c) } }
            return
        };
        let all = View::sum(&v.buy, |p| p >= at - EPS);
        let first = o.ahead.is_none();
        (o.ahead, o.next) = (Some(all), c.after(5.0));
        if c.past(o.part.as_ref().map_or(c.now, |p| p.last), 10.0) && let Some(p) = advice.filter(|p| (p - at).abs() > EPS) { (o.goal, o.next) = (Some(p), c.now) }
        if first && o.moves == 0 { let t = format!("{} is in line at {}, {}.", o.to.full(), cents(at), if all < 1.0 { "with nobody else at that price or better".into() } else { format!("with about {} other shares at that price or better", count(all.round())) }); self.say(c, t) }
    }

    /* ---------- the whole account ---------- */
    /// Markets whose price we need: everything held, and everything that was.
    pub fn slugs(&self, w: &Whole) -> BTreeSet<String> { w.held.iter().map(|h| h.of.slug.clone()).chain(self.bets.iter().map(|b| b.to.slug.clone())).chain(self.theirs.iter().map(|h| h.slug.clone())).collect() }
    /// Keep the last price before each game. It comes from what was already fetched.
    pub fn starts(&mut self, look: impl Fn(&Target) -> Option<Glance>) { for b in &mut self.bets { b.tale.kick.see(&b.to, look(&b.to)) } }
    /// The account as they show it now, and the long side's price in its markets. True: that price is final.
    pub fn saw(&mut self, w: Whole, prices: &[(String, f64, bool)], c: Clock) {
        if std::mem::take(&mut self.bad) { self.say(c, "Your Polymarket key works again.".into()) }
        // Money put in or taken out never counts as won or lost, because only what's held is counted, at what it's worth.
        for (slug, p, _) in prices {
            let side = |long: bool| if long { 1.0 } else { -1.0 };
            let n: f64 = self.bets.iter().filter(|b| b.to.slug == *slug).map(|b| b.shares * side(b.to.long)).chain(self.theirs.iter().filter(|h| h.slug == *slug).map(|h| h.shares * side(h.long))).sum();
            if let Some(old) = self.marks.insert(slug.clone(), *p) { self.day.won += n * (p - old) }
        }
        // Until this look, it was the day before's.
        if !self.today(c) { self.day = Day { n: tempo::et(c.now).n, won: 0.0, hit: false } }
        for (slug, p, _) in prices.iter().filter(|x| x.2) { self.settle(slug, *p, c) }
        // With an order of ours on its way, or only just over, their count can be a moment behind.
        let late = LATE;
        let busy: BTreeSet<String> = self.orders.iter().filter(|o| o.end.is_none_or(|t| !c.past(t, late))).map(|o| o.to.slug.clone()).collect();
        let there = |t: &Target| w.held.iter().filter(|h| h.of.slug == t.slug && h.of.long == t.long).map(|h| h.of.shares).sum::<f64>();
        self.odd = None;
        for b in &mut self.bets {
            b.low = if busy.contains(&b.to.slug) || there(&b.to) >= b.shares - EPS { None } else { b.low.or(Some(c.now)) };
            if b.low.is_some_and(|t| c.past(t, 60.0)) { self.odd = Some((b.to.slug.clone(), b.at - 5000)) }
        }
        // More shares than we bought are the customer's own, unless a sale of ours was canceled.
        let mut theirs = vec![];
        // Nothing can happen anymore in a market that's over, even if they still list it.
        let over = |slug: &str| prices.iter().any(|x| x.2 && x.0 == slug);
        for h in w.held.iter().filter(|h| !over(&h.of.slug)) {
            let (slug, long, old) = (&h.of.slug, h.of.long, self.other(&h.of.slug, h.of.long));
            let n = if busy.contains(slug) { old } else { h.of.shares - self.bet(slug, long).map_or(0.0, |b| b.shares) };
            if n > old + EPS && let Some(o) = self.orders.iter().find(|o| !o.buy && o.got.shares > EPS && o.to.slug == *slug && o.to.long == long) { self.odd = Some((slug.clone(), o.at - 5000)) }
            if n > EPS { theirs.push(Held { shares: n, cost: h.of.cost * (n / h.of.shares).min(1.0), ..h.of.clone() }) }
        }
        self.theirs = theirs;
        let keep: BTreeSet<String> = self.slugs(&w).into_iter().chain(busy).collect();
        self.marks.retain(|k, _| keep.contains(k));
        (self.seen, self.at, self.due, self.fails) = (Some(w), c.now, i64::MAX, 0);
        // Between two looks the money and the bets can be from different moments, and that isn't a gain or a fall.
        if self.practice && self.same() && let Some(x) = self.worth() { self.history.worth(x, c) }
        self.judge(c);
    }
    pub fn unseen(&mut self, why: Oops, c: Clock) { self.due = c.after(wait(self.fails + 1)); self.fails += 1; if why == Oops::Key { self.broke(c) } }
    fn settle(&mut self, slug: &str, v: f64, c: Clock) {
        while let Some(k) = self.bets.iter().position(|b| b.to.slug == slug) {
            let mut b = self.bets.remove(k);
            let (each, name) = (if b.to.long { v } else { 1.0 - v }, b.to.full());
            let (n, pay) = (count(b.shares), b.shares * each);
            b.tale.back += pay;
            self.close(b.clone(), Some(each), c);
            self.say(c, if each > 0.995 { format!("{name} won. Your {n} shares paid {}. They cost {}.", money(pay), money(b.cost)) } else if each < 0.005 { format!("{name} lost. Your {n} shares had cost {}.", money(b.cost)) } else { format!("{name} ended at {} a share. Your {n} shares paid {}. They cost {}.", cents(each), money(pay), money(b.cost)) });
        }
    }
    /// Their count of our shares doesn't match ours, and the market isn't over. Theirs is the one that matters.
    pub fn gone(&mut self, slug: &str, r: Said<Vec<Trade>>, c: Clock) {
        let trades = match r { Ok(t) => t, Err(x) => return self.unseen(x, c) };
        self.odd = None;
        // A sale they cancel gives the shares back, and takes the money.
        for i in 0..self.orders.len() {
            let o = &self.orders[i];
            let (to, g, basis) = (o.to.clone(), o.got, o.basis);
            if o.buy || o.end.is_none() || to.slug != slug || g.shares < EPS { continue }
            let n = trades.iter().filter(|t| t.void && t.at >= o.at - 2000 && o.end.is_some_and(|e| t.at <= e + 2000)).map(|t| t.shares).sum::<f64>().min(g.shares).min(self.other(slug, to.long));
            if n < EPS { continue }
            let (k, mark) = (n / g.shares, self.price(slug, to.long).unwrap_or(0.0));
            let back = k * (g.usd - g.fee);
            self.day.won += n * mark - back;
            let o = &mut self.orders[i];
            (o.got, o.basis) = (Got { shares: g.shares - n, usd: g.usd * (1.0 - k), fee: g.fee * (1.0 - k) }, basis * (1.0 - k));
            match self.bets.iter_mut().find(|b| b.to.slug == slug && b.to.long == to.long) { Some(b) => (b.shares, b.cost) = (b.shares + n, b.cost + basis * k), None => self.bets.insert(0, Bet { to: to.clone(), shares: n, cost: basis * k, at: o.at, low: None, tale: Tale::default() }) }
            for h in &mut self.theirs { if h.slug == slug && h.long == to.long { (h.cost, h.shares) = (h.cost * (1.0 - n / h.shares), h.shares - n) } }
            self.theirs.retain(|h| h.shares > EPS);
            self.tell(c, format!("Polymarket canceled your sale of {}.", to.full()), format!("Polymarket canceled a sale. You have {} shares of {} again, and the {} went back.", count(n), to.full(), money(back)));
        }
        for k in (0..self.bets.len()).rev() {
            let b = &self.bets[k];
            let (long, at) = (b.to.long, b.at);
            let miss = b.shares - self.there(slug, long);
            if b.to.slug != slug || miss < EPS || b.low.is_none_or(|t| !c.past(t, 60.0)) { continue }
            let void = trades.iter().filter(|t| t.void && t.at >= at - 5000).map(|t| t.shares).sum::<f64>().min(miss);
            let mark = self.price(slug, long).unwrap_or(0.0);
            let b = &mut self.bets[k];
            let (each, name) = (b.cost / b.shares, b.to.full());
            // A canceled trade gives the money back, so it was neither won nor lost.
            self.day.won -= void * (mark - each);
            (b.cost, b.shares, b.low) = (b.cost - miss * each, b.shares - miss, None);
            self.bets.retain(|b| b.shares > EPS);
            if void > EPS { self.tell(c, format!("Polymarket canceled {} of your shares of {name}.", count(void)), format!("Polymarket canceled a trade: {} shares of {name} are gone, and so is what they cost.", count(void))) }
            if miss - void > EPS { self.say(c, format!("{} shares of {name} aren’t in your Polymarket account anymore, so we stopped counting them.", count(miss - void))) }
        }
    }
    /// The day's limit. Once reached it stays that way until tomorrow, even if prices come back.
    fn judge(&mut self, c: Clock) {
        let Some(l) = self.limits.filter(|l| self.on && !self.day.hit && self.lost() >= l.day - 1e-9) else { return };
        self.day.hit = true;
        let ids: Vec<String> = self.active().filter(|o| o.buy).map(|o| o.id.clone()).collect();
        for id in &ids { self.leave(id, "You reached your limit for the day.", c); }
        self.tell(c, format!("you’re down {} today, so nothing new until tomorrow.", money(self.lost())), format!("You’re down {} today, and your limit is {}. Nothing new until tomorrow{}.", money(self.lost()), money(l.day), if ids.is_empty() { "" } else { ", and your orders are leaving the line" }));
    }
    fn broke(&mut self, c: Clock) {
        self.due = c.after(60.0);
        if std::mem::replace(&mut self.bad, true) { return }
        let n = self.active().filter(|o| o.part.is_some()).count();
        self.tell(c, "your Polymarket key stopped working.".into(), format!("Your Polymarket key stopped working, so we can’t do anything there.{}", match n { 0 => "", 1 => " One order may still be in line: check it in the Polymarket app.", _ => " Some orders may still be in line: check them in the Polymarket app." }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Random enough for a test, and the same every time.
    struct Rng(u64);
    impl Rng {
        fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D) }
        fn next(&mut self) -> f64 { self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 }
        fn below(&mut self, n: usize) -> usize { ((self.next() * n as f64) as usize).min(n - 1) }
    }
    #[test]
    fn a_clock_that_goes_back_stops_nothing() {
        let mut a = ready();
        a.add(Order::buy("abc".into(), to("s", true), How::Line, 20.0, Some(0.39), 0, &view(0.39, 0.40), at(3600.0)).unwrap(), at(3600.0)).unwrap();
        (a.orders[0].next, a.at, a.due) = (at(3605.0).now, at(3600.0).now, i64::MAX);
        // An hour back: nobody would look at it for an hour.
        assert!(!a.due(at(0.0), true));
        a.rewind(at(0.0));
        assert!(a.due(at(0.0), false) && a.at == 0 && a.next(at(0.0), true).is_some());
        // What was pressed before doesn't count for an hour more, and a moment ahead is nothing strange.
        assert!(!a.orders.iter().any(|o| o.end.is_none() && o.fresh > at(0.0).now));
        let mut b = ready();
        (b.due, b.at) = (at(50.0).now, at(1.0).now);
        b.rewind(at(0.0));
        assert_eq!((b.due, b.at), (at(50.0).now, at(1.0).now));
    }
    #[test]
    fn sent_again_after_a_restart_it_keeps_its_name() {
        let mut a = ready();
        a.add(Order::buy("abc".into(), to("s", true), How::Now, 20.0, None, 0, &view(0.39, 0.40), at(1.0)).unwrap(), at(1.0)).unwrap();
        let Some(Todo::Place(id, x)) = a.next(at(1.0), false) else { panic!("nothing to place") };
        let x = Send { shares: (x.shares * 100.0).floor() / 100.0, ..x };
        let first = a.sending(&id, x, at(1.0)).unwrap();
        assert_eq!(first.key, format!("wc-abc-1-{}", T0 + 1000));
        a.answered(&id, Err(Oops::Unknown), at(2.0));
        let mut b: Real = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        b.index(&id).map(|i| b.orders[i].again = true);
        let again = b.orders[0].part.clone().unwrap().send;
        assert_eq!(b.sending(&id, again, at(9.0)).unwrap().key, first.key);
    }
    /// Noon in New York on December 23, 2026.
    const T0: i64 = 1_798_045_200_000;
    fn at(s: f64) -> Clock { Clock { now: T0 + (s * 1000.0) as i64, pace: 1.0 } }
    fn to(slug: &str, long: bool) -> Target { Target { cat: "nba".into(), league: "nba".into(), event: "1".into(), slug: slug.into(), title: "CHA Hornets vs. ORL Magic".into(), pick: if long { "Hornets" } else { "Magic" }.into(), long, start: T0 + 7 * 3_600_000, rate: 0.0695, tick: 0.01, game: true } }
    fn view(bid: f64, ask: f64) -> View { View { buy: vec![(bid, 500.0), (bid - 0.01, 900.0)], sell: vec![(ask, 300.0), (ask + 0.01, 1000.0)], open: true, ..View::default() } }
    fn own(slug: &str, long: bool, n: f64) -> Own { Own { of: Held { slug: slug.into(), title: String::new(), pick: String::new(), long, shares: n, cost: 0.0 }, free: n } }
    fn whole(l: &[(&str, bool, f64)]) -> Whole { Whole { cash: 1000.0, tied: 0.0, held: l.iter().filter(|x| x.2 > EPS).map(|x| own(x.0, x.1, x.2)).collect() } }
    /// Connected, with limits, and on.
    fn ready() -> Real {
        let mut a = Real::new("locked".into());
        a.set_limits(Limits::default(), at(0.0));
        (a.on, a.state) = (true, "NY".into());
        a.saw(whole(&[]), &[], at(0.0));
        a
    }
    fn seen(id: &str, state: Where, filled: f64, each: f64, fee: f64) -> Seen { Seen { id: id.into(), state, filled, usd: filled * each, fee } }
    /// Press the button, and stop right after it's written down.
    fn sent(a: &mut Real, o: Order, c: Clock) -> (String, Send) {
        a.add(o, c).unwrap();
        if let Some(Todo::Plan(id)) = a.next(c, false) { a.planned(&id, Some(&view(0.40, 0.41)), Some(0.39), c) }
        let Some(Todo::Place(id, s)) = a.next(c, false) else { panic!("nothing to place") };
        let s = a.sending(&id, s, c).unwrap();
        (id, s)
    }
    fn buy(how: How, usd: f64, price: Option<f64>, c: Clock) -> Order { let mut o = Order::buy(format!("o{}", c.now), to("m", true), how, usd, price, 0, &view(0.40, 0.41), c).unwrap(); o.shares = (o.shares * 100.0).floor() / 100.0; o }
    fn again(a: &Real) -> Real { serde_json::from_str(&serde_json::to_string(a).unwrap()).unwrap() }

    #[test]
    fn what_you_type_is_the_most_that_can_leave() {
        // 41¢ for sale, so at most 42¢: 42¢ + 0.0695 × 0.42 × 0.58 = 43.693¢ a share, and (25 − 0.01) / 0.43693 = 57.19 shares.
        let o = buy(How::Now, 25.0, None, at(0.0));
        assert_eq!((o.shares, o.price), (57.19, 0.42));
        assert!((o.most() - (57.19 * 0.42 + 0.97)).abs() < 1e-9 && o.most() <= 25.0, "{}", o.most());
        // Never more than 2¢ above the best seller, even when that isn't enough shares.
        assert_eq!(buy(How::Now, 2000.0, None, at(0.0)).price, 0.43);
        // Waiting has no fee: 60 shares at 40¢ are $24.
        let o = buy(How::Line, 24.0, None, at(0.0));
        assert!((o.shares, o.price) == (60.0, 0.40) && (o.most() - 24.0).abs() < 1e-9);
        for usd in [1.0, 3.33, 25.0, 99.99] { for ask in [0.02, 0.11, 0.41, 0.5, 0.77, 0.97] { let o = Order::buy("x".into(), to("m", true), How::Now, usd, None, 0, &view(ask - 0.01, ask), at(0.0)).unwrap(); assert!(o.most() <= usd + 1e-9, "{usd} {ask} {}", o.most()) } }
        let no = |how, price, early, v: &View, c| Order::buy("x".into(), to("m", true), how, 10.0, price, early, v, c).is_err();
        assert!(no(How::Line, Some(0.41), 0, &view(0.40, 0.41), at(0.0)) && no(How::Line, None, 0, &view(0.40, 0.41), at(7.0 * 3600.0)) && no(How::Line, None, 60, &view(0.40, 0.41), at(6.0 * 3600.0)));
    }
    #[test]
    fn limits_stand_in_front_of_every_buy() {
        let mut a = ready();
        let err = |a: &Real, o: Order| a.allow(&o).unwrap_err();
        assert!(err(&a, buy(How::Now, 26.0, None, at(1.0))).contains("your limit for one order is $25"));
        // Three orders of $25 in other markets, in three ways of being at risk: in line, unanswered, and bought.
        for (k, slug) in ["b", "c", "d"].iter().enumerate() {
            let mut o = buy(if k == 0 { How::Line } else { How::Now }, 25.0, None, at(k as f64 + 1.0));
            o.to = to(slug, true);
            let (id, s) = sent(&mut a, o, at(k as f64 + 1.0));
            match k { 0 => a.answered(&id, Ok(seen("x", Where::Waiting, 0.0, 0.0, 0.0)), at(2.0)), 1 => a.answered(&id, Err(Oops::Unknown), at(3.0)), _ => a.answered(&id, Ok(seen("y", Where::Filled, s.shares, s.price, 0.97)), at(4.0)) }
        }
        assert!((a.risk() - 75.0).abs() < 0.05, "{}", a.risk());
        assert!(a.allow(&buy(How::Now, 24.9, None, at(5.0))).is_ok());
        a.limits = Some(Limits { risk: 90.0, ..Limits::default() });
        assert!(err(&a, buy(How::Now, 20.0, None, at(5.0))).contains("a new order can cost $15"), "{}", err(&a, buy(How::Now, 20.0, None, at(5.0))));
        // Off, stopped, disconnected, or with a dead key: nothing new. The same market twice: no.
        let with = |f: &dyn Fn(&mut Real)| { let mut b = a.clone(); f(&mut b); b.allow(&buy(How::Now, 5.0, None, at(5.0))).unwrap_err() };
        assert!(with(&|b| b.on = false).contains("off") && with(&|b| b.bad = true).contains("key") && with(&|b| b.bye = true).contains("Connect") && with(&|b| b.limits = None).contains("limits"));
        let mut o = buy(How::Now, 5.0, None, at(5.0));
        o.to = to("c", true);
        assert!(err(&a, o.clone()).contains("still finding out"));
        o.to = to("b", true);
        assert!(err(&a, o).contains("already have"));
        // The other side of something held would sell it.
        a.saw(whole(&[("m", false, 5.0)]), &[], at(6.0));
        assert!(err(&a, buy(How::Now, 5.0, None, at(6.0))).contains("other side"));
        // Lower limits: what doesn't fit anymore leaves.
        a.set_limits(Limits { risk: 60.0, order: 25.0, day: 50.0 }, at(7.0));
        assert_eq!(a.active().filter(|o| o.quit.is_some()).count(), 1);
        assert!(Limits { risk: 10.0, order: 11.0, day: 5.0 }.check().is_err() && Limits { risk: f64::NAN, order: 1.0, day: 5.0 }.check().is_err() && Limits { risk: 0.0, order: 0.0, day: 5.0 }.check().is_err());
        assert!(Limits { risk: 10.0, order: 5.0, day: 51.0 }.above(Some(Limits::default())) && !Limits { risk: 10.0, order: 5.0, day: 5.0 }.above(Some(Limits::default())) && Limits::default().above(None));
    }
    #[test]
    fn the_day_ends_at_the_limit() {
        let mut a = ready();
        let (id, s) = sent(&mut a, buy(How::Now, 25.0, None, at(1.0)), at(1.0));
        a.answered(&id, Ok(seen("x", Where::Filled, s.shares, 0.41, 0.96)), at(2.0));
        // Bought at 41¢, worth 41¢: down the fee so far.
        assert!((a.lost() - 0.96).abs() < 1e-9);
        a.limits = Some(Limits { day: 20.0, ..Limits::default() });
        let held = |p: f64| ([("m".to_string(), p, false)], whole(&[("m", true, 57.19)]));
        let mut o = buy(How::Line, 5.0, None, at(20.0));
        o.to = to("n", true);
        let (w, _) = sent(&mut a, o, at(20.0));
        a.answered(&w, Ok(seen("w", Where::Waiting, 0.0, 0.0, 0.0)), at(20.0));
        // $300 more in the account isn't a win: 57.19 shares falling 41¢ to 21¢ are $11.44.
        let (p, mut h) = held(0.21);
        h.cash += 300.0;
        a.saw(h, &p, at(30.0));
        assert!((a.lost() - 0.96 - 57.19 * 0.2).abs() < 1e-9 && !a.day.hit);
        let mut o = buy(How::Now, 10.0, None, at(31.0));
        o.to = to("k", true);
        assert!(a.allow(&o).unwrap_err().contains("so a new order can cost $7.60 at most"), "{}", a.allow(&o).unwrap_err());
        // And taking $900 out isn't a loss, but falling to 5¢ is.
        let (p, mut h) = held(0.05);
        h.cash = 100.0;
        a.saw(h, &p, at(40.0));
        assert!(a.day.hit && a.active().all(|o| o.quit.is_some()) && a.log[0].text.contains("Nothing new until tomorrow, and your orders are leaving the line") && a.news.last().unwrap() == "Real money: you’re down $21.55 today, so nothing new until tomorrow.");
        // It stays that way even if the price comes back, and selling still works.
        let (p, h) = held(0.41);
        a.saw(h, &p, at(50.0));
        assert!(a.allow(&o).unwrap_err().contains("until tomorrow") && a.allow(&Order::sell("s".into(), &a.bets[0], &view(0.40, 0.41), at(50.0)).unwrap()).is_ok());
        // Tomorrow is a new day, starting from tomorrow's first prices.
        let (p, h) = held(0.30);
        a.saw(h, &p, at(12.5 * 3600.0));
        assert!(!a.day.hit && a.lost() == 0.0);
    }
    #[test]
    fn an_order_without_an_answer_is_found_not_repeated() {
        // Written down, sent, and then we crash. After starting again, the first thing is to look for it.
        let mut a = ready();
        let (id, s) = sent(&mut a, buy(How::Line, 20.0, None, at(0.0)), at(0.0));
        let mut b = again(&a);
        assert!(b.next(at(1.0), false) != Some(Todo::Place(id.clone(), s.clone())) && (b.risk() - 20.0).abs() < 0.01);
        assert_eq!(b.next(at(3.0), false), Some(Todo::Find(id.clone(), s.clone(), T0 - 2000)));
        b.found(&id, Ok((Some(seen("x9", Where::Waiting, 0.0, 0.0, 0.0)), vec![])), at(3.0));
        assert_eq!(b.active().next().unwrap().part.as_ref().unwrap().id, "x9");
        // No trace of it: the same order again, under the same name, while the press still counts.
        let mut b = again(&a);
        b.found(&id, Ok((None, vec![])), at(3.0));
        assert!(!matches!(b.next(at(5.0), false), Some(Todo::Place(..))));
        b.found(&id, Ok((None, vec![])), at(7.0));
        assert_eq!(b.next(at(7.0), false), Some(Todo::Place(id.clone(), s.clone())));
        assert_eq!(b.sending(&id, s.clone(), at(7.0)), Some(s.clone()));
        // Being refused now says nothing about the first try, so it stays in doubt, and at risk. But it isn't sent a third time.
        for no in [Err(Oops::No("no money".into())), Ok(seen("x7", Where::Refused("no money".into()), 0.0, 0.0, 0.0))] {
            let mut b = b.clone();
            b.answered(&id, no, at(8.0));
            assert!((b.risk() - 20.0).abs() < 0.01 && b.active().next().unwrap().checking());
            b.found(&id, Ok((None, vec![])), at(20.0));
            assert!(matches!(b.next(at(30.0), false), Some(Todo::Find(..))) && b.risk() > 19.0);
            // The first try got in after all.
            b.found(&id, Ok((Some(seen("x9", Where::Waiting, 0.0, 0.0, 0.0)), vec![])), at(30.0));
            assert!(matches!(b.next(at(31.0), false), Some(Todo::Cancel(_, x, _)) if x == "x9"));
        }
        b.answered(&id, Err(Oops::Unknown), at(8.0));
        // Asked to leave: never sent again. 90 seconds after the last try, with no trace, it's over and nothing was bought.
        b.leave(&id, "You took it out of the line.", at(9.0));
        b.found(&id, Ok((None, vec![])), at(90.0));
        assert!(matches!(b.next(at(93.0), false), Some(Todo::Find(..))) && b.risk() > 19.0);
        b.found(&id, Ok((None, vec![])), at(97.5));
        assert!(b.active().next().is_none() && b.risk() == 0.0 && b.bets.is_empty());
    }
    #[test]
    fn an_unanswered_buy_that_went_through_is_ours() {
        for long in [true, false] {
            let mut a = ready();
            let mut o = buy(How::Now, 25.0, None, at(0.0));
            o.to = to("m", long);
            let (id, s) = sent(&mut a, o, at(0.0));
            a.answered(&id, Err(Oops::Unknown), at(12.0));
            let p = |x: f64| if long { x } else { 1.0 - x };
            let t = |shares: f64, price: f64, taker: bool, void: bool| Trade { id: String::new(), slug: "m".into(), price: p(price), shares, at: T0 + 500, taker, void };
            // 20 at 41¢ and 10 at 42¢ are ours. The others: too expensive, someone's place in line, or canceled.
            let l = vec![t(20.0, 0.41, true, false), t(10.0, 0.42, true, false), t(5.0, 0.44, true, false), t(5.0, 0.41, false, false), t(5.0, 0.41, true, true)];
            a.saw(whole(&[("m", long, 30.0)]), &[], at(13.0));
            a.found(&id, Ok((None, l)), at(13.0));
            assert!(a.active().next().is_none() && a.bets.len() == 1);
            // 20 × 0.41 + 10 × 0.42 = $12.40, and 0.0695 × 30 × 0.41333 × 0.58667 = 50.56¢, up to 51¢.
            assert!((a.bets[0].shares, (a.bets[0].cost - 12.91).abs() < 1e-9) == (30.0, true), "{} {}", a.bets[0].cost, s.shares);
            // They show 40 shares and no trades. When time is up, those are ours, at the worst price.
            let mut b = ready();
            let (id, _) = sent(&mut b, buy(How::Now, 25.0, None, at(0.0)), at(0.0));
            b.saw(whole(&[("m", true, 40.0)]), &[], at(20.0));
            b.found(&id, Ok((None, vec![])), at(20.0));
            assert!(b.active().count() == 1);
            b.found(&id, Ok((None, vec![])), at(91.0));
            assert!(b.bets[0].shares == 40.0 && (b.bets[0].cost - 40.0 * 0.42 - 0.68).abs() < 1e-9 && b.active().next().is_none());
            // They show a trade and no shares. It may be an earlier order's, or their count is late: wait longer, still at risk in full.
            let mut b = ready();
            let (id, _) = sent(&mut b, buy(How::Now, 25.0, None, at(0.0)), at(0.0));
            let one = vec![Trade { price: 0.41, ..t(9.0, 0.41, true, false) }];
            for s in [10.0, 91.0, 350.0] { b.found(&id, Ok((None, one.clone())), at(s)); assert!(b.risk() > 24.0 && b.active().count() == 1) }
            b.found(&id, Ok((None, one)), at(361.0));
            assert!(b.bets.is_empty() && b.active().next().is_none());
        }
    }
    #[test]
    fn a_purchase_during_a_cancel_counts() {
        let mut a = ready();
        let (id, s) = sent(&mut a, buy(How::Line, 24.0, None, at(0.0)), at(0.0));
        a.answered(&id, Ok(seen("x", Where::Waiting, 0.0, 0.0, 0.0)), at(1.0));
        a.looked(&id, Ok(seen("x", Where::Waiting, 10.0, 0.40, 0.0)), at(6.0));
        assert!(a.bets[0].shares == 10.0 && (a.risk() - 24.0).abs() < 1e-9 && a.news == ["Real money: bought 10 shares of Hornets at 40¢."]);
        a.leave(&id, "You took it out of the line.", at(7.0));
        assert_eq!(a.next(at(7.0), false), Some(Todo::Cancel(id.clone(), "x".into(), "m".into())));
        // The cancel got lost, so it's still there. Then it's asked again, and meanwhile 15 more were bought.
        a.canceled(&id, Err(Oops::Unknown), at(8.0));
        assert_eq!(a.next(at(8.0), false), Some(Todo::Look(id.clone(), "x".into(), s.clone())));
        a.looked(&id, Ok(seen("x", Where::Waiting, 10.0, 0.40, 0.0)), at(8.0));
        assert_eq!(a.next(at(11.0), false), Some(Todo::Cancel(id.clone(), "x".into(), "m".into())));
        a.canceled(&id, Ok(()), at(11.0));
        a.looked(&id, Ok(seen("x", Where::Over, 25.0, 0.40, 0.0)), at(11.5));
        assert!(a.active().next().is_none() && a.bets[0].shares == 25.0 && (a.risk() - 10.0).abs() < 1e-9);
        assert_eq!(a.orders[0].note, "Bought 25 of 60 shares of Hornets at 40¢. That’s $10, no fee. You took it out of the line.");
        assert_eq!(a.news.last().unwrap(), "Real money: bought 25 of 60 shares of Hornets at 40¢.");
        // An old answer arriving late changes nothing.
        a.looked(&id, Ok(seen("x", Where::Waiting, 10.0, 0.40, 0.0)), at(12.0));
        assert!(a.bets[0].shares == 25.0);
    }
    #[test]
    fn the_smart_maker_moves_one_order_at_a_time() {
        let mut a = ready();
        let (id, s) = sent(&mut a, buy(How::Smart, 24.0, Some(0.42), at(0.0)), at(0.0));
        // A person pressed the button for the first one.
        assert!(s.human && s.price <= 0.42 && s.shares <= 24.0 / 0.42);
        a.answered(&id, Ok(seen("x1", Where::Waiting, 0.0, 0.0, 0.0)), at(1.0));
        // Others now pay more than we do.
        let mut v = view(0.41, 0.43);
        v.buy = vec![(0.41, 200.0), (s.price, 500.0)];
        assert_eq!(a.next(at(1.0), false), None, "the line it reads now can still be from before");
        assert_eq!(a.next(at(4.0), false), Some(Todo::Plan(id.clone())));
        a.planned(&id, Some(&v), Some(0.41), at(4.0));
        assert!(matches!(a.next(at(9.0), false), Some(Todo::Look(..))), "moved too soon");
        a.looked(&id, Ok(seen("x1", Where::Waiting, 7.0, s.price, 0.0)), at(12.0));
        a.planned(&id, Some(&v), Some(0.41), at(12.0));
        assert_eq!(a.next(at(12.0), false), Some(Todo::Cancel(id.clone(), "x1".into(), "m".into())));
        a.canceled(&id, Ok(()), at(12.0));
        // Nothing new until the old one is surely out.
        a.looked(&id, Err(Oops::Later), at(12.5));
        assert!(!matches!(a.next(at(14.0), false), Some(Todo::Place(..))));
        a.looked(&id, Ok(seen("x1", Where::Over, 9.0, s.price, 0.0)), at(14.0));
        let Some(Todo::Place(_, t)) = a.next(at(14.0), false) else { panic!() };
        let t = a.sending(&id, t, at(14.0)).unwrap();
        assert!(t.key != s.key && !t.human && t.price > s.price && t.price <= 0.42 && (t.shares - (s.shares - 9.0)).abs() < 1e-9);
        // The day's limit is reached in between: the next move doesn't happen.
        a.answered(&id, Ok(seen("x2", Where::Refused("Someone already sells at that price.".into()), 0.0, 0.0, 0.0)), at(15.0));
        assert!(matches!(a.next(at(18.0), false), Some(Todo::Plan(_))));
        a.planned(&id, Some(&v), Some(0.41), at(18.0));
        a.day.hit = true;
        let Some(Todo::Place(_, t)) = a.next(at(18.0), false) else { panic!() };
        assert!(a.sending(&id, t, at(18.0)).is_none() && a.active().next().is_none() && a.orders[0].note.contains("until tomorrow"), "{}", a.orders[0].note);
        // Taken out in their app: it isn't put back.
        let mut a = ready();
        let (id, _) = sent(&mut a, buy(How::Smart, 24.0, None, at(0.0)), at(0.0));
        a.answered(&id, Ok(seen("x", Where::Waiting, 0.0, 0.0, 0.0)), at(1.0));
        a.looked(&id, Ok(seen("x", Where::Over, 0.0, 0.0, 0.0)), at(6.0));
        assert!(a.active().next().is_none() && a.orders[0].note.contains("took it out of the line") && a.news.last().unwrap() == "Real money: your order for Hornets ended without buying anything.");
        // Its time is up and they still show it: we take it out ourselves.
        let mut a = ready();
        let (id, _) = sent(&mut a, buy(How::Line, 24.0, None, at(0.0)), at(0.0));
        a.answered(&id, Ok(seen("x", Where::Waiting, 0.0, 0.0, 0.0)), at(1.0));
        a.orders[0].book = false;
        assert!(matches!(a.next(at(7.0 * 3600.0 + 1.0), false), Some(Todo::Look(..))));
        assert!(matches!(a.next(at(7.0 * 3600.0 + 3.0), false), Some(Todo::Cancel(..))));
        a.looked(&id, Ok(seen("x", Where::Over, 0.0, 0.0, 0.0)), at(7.0 * 3600.0 + 4.0));
        assert!(a.orders[0].note == "Didn’t buy Hornets. Its time in line was up." && a.news.len() == 1);
    }
    #[test]
    fn stop_means_stop() {
        let mut a = ready();
        let (id, s) = sent(&mut a, buy(How::Line, 24.0, None, at(0.0)), at(0.0));
        a.answered(&id, Err(Oops::Unknown), at(1.0));
        assert_eq!(a.stop("You pressed Stop everything.", at(2.0)), 1);
        assert!(!a.on && a.sending(&id, s, at(8.0)).is_none());
        a.found(&id, Ok((Some(seen("x", Where::Waiting, 0.0, 0.0, 0.0)), vec![])), at(8.0));
        assert!(matches!(a.next(at(9.0), false), Some(Todo::Cancel(..))));
        // It stops even with a disk that doesn't work, a dead key says so, and disconnecting waits for the line to be empty.
        a.bye = true;
        assert!(!a.forget(at(9.0)));
        a.canceled(&id, Ok(()), at(9.0));
        a.looked(&id, Ok(seen("x", Where::Over, 0.0, 0.0, 0.0)), at(9.0));
        assert!(a.news.is_empty() && a.forget(at(10.0)) && a.key.is_empty() && a.next(at(99.0), true).is_none());
        let mut a = ready();
        let (id, _) = sent(&mut a, buy(How::Line, 24.0, None, at(0.0)), at(0.0));
        a.unsent(&id, at(0.0));
        assert!(a.active().next().is_none() && a.risk() == 0.0);
        let (id, _) = sent(&mut a, buy(How::Line, 24.0, None, at(1.0)), at(1.0));
        a.answered(&id, Ok(seen("x", Where::Waiting, 0.0, 0.0, 0.0)), at(1.0));
        a.looked(&id, Err(Oops::Key), at(2.0));
        assert!(a.bad && a.log[0].text.contains("One order may still be in line") && a.news.last().unwrap() == "Real money: your Polymarket key stopped working." && a.risk() > 23.0);
        a.saw(whole(&[]), &[], at(70.0));
        assert!(!a.bad);
    }
    #[test]
    fn selling_settling_and_canceled_trades() {
        let mut a = ready();
        let (id, _) = sent(&mut a, buy(How::Now, 25.0, None, at(0.0)), at(0.0));
        a.answered(&id, Ok(seen("x", Where::Filled, 57.19, 0.41, 0.96)), at(1.0));
        let cost = 57.19 * 0.41 + 0.96;
        a.saw(whole(&[("m", true, 100.0)]), &[("m".into(), 0.41, false)], at(20.0));
        assert!(a.theirs.is_empty(), "too soon to tell");
        a.saw(whole(&[("m", true, 100.0)]), &[("m".into(), 0.41, false)], at(100.0));
        // The other 42.81 are the customer's own.
        assert!((a.theirs[0].shares - 42.81).abs() < 1e-9 && (a.risk() - cost).abs() < 1e-9);
        let mut o = Order::sell("s".into(), &a.bets[0], &view(0.45, 0.46), at(110.0)).unwrap();
        assert!((o.shares, o.price, o.buy) == (57.19, 0.40, false));
        o.shares = 60.0;
        assert!(a.allow(&o).is_err());
        o.shares = 57.19;
        a.stop("", at(110.0));
        let b = a.clone();
        let (id, s) = sent(&mut a, o, at(110.0));
        assert!(!s.buy && s.price == 0.40);
        a.answered(&id, Ok(seen("y", Where::Over, 20.0, 0.45, 0.34)), at(111.0));
        assert!((a.bets[0].shares - 37.19).abs() < 1e-9 && (a.bets[0].cost - cost * 37.19 / 57.19).abs() < 1e-9);
        assert!(a.orders[0].note.starts_with("Sold 20 of 57.19 shares of Hornets at 45¢. You got $8.66 after the fee, $0.12 more than they cost."), "{}", a.orders[0].note);
        // They cancel that sale: the shares come back, and the money goes.
        let won = a.day.won;
        a.saw(whole(&[("m", true, 100.0)]), &[], at(210.0));
        assert_eq!(a.next(at(210.0), false), Some(Todo::Trace("m".into(), T0 + 105_000)));
        a.gone("m", Ok(vec![Trade { id: "t".into(), slug: "m".into(), price: 0.45, shares: 20.0, at: T0 + 110_500, taker: true, void: true }]), at(210.0));
        assert!((a.bets[0].shares - 57.19).abs() < 1e-9 && (a.bets[0].cost - cost).abs() < 1e-9 && (a.day.won - (won - 8.66 + 20.0 * 0.41)).abs() < 1e-9 && (a.theirs[0].shares - 42.81).abs() < 1e-9);
        // It ends: 57.19 shares pay $57.19, or nothing.
        for (v, text) in [(1.0, "Hornets won. Your 57.19 shares paid $57.19. They cost $24.41."), (0.0, "Hornets lost. Your 57.19 shares had cost $24.41."), (0.5, "Hornets ended at 50¢ a share. Your 57.19 shares paid $28.60. They cost $24.41.")] {
            let mut b = b.clone();
            b.saw(whole(if v == 1.0 { &[("m", true, 100.0)] } else { &[] }), &[("m".into(), v, true)], at(9000.0));
            assert!(b.bets.is_empty() && b.theirs.is_empty() && b.log[0].text == text && (b.day.won - (100.0 * (v - 0.41) - 0.96)).abs() < 1e-9, "{} {}", b.log[0].text, b.day.won);
        }
        // Fewer shares there than we bought: not at once, because their count can be late. Then theirs is the one that counts.
        let mut b = b.clone();
        b.saw(whole(&[("m", true, 27.19)]), &[], at(120.0));
        b.saw(whole(&[("m", true, 27.19)]), &[], at(170.0));
        assert!(b.bets[0].shares == 57.19 && !matches!(b.next(at(170.0), true), Some(Todo::Trace(..))));
        b.saw(whole(&[("m", true, 27.19)]), &[], at(181.0));
        assert!(matches!(b.next(at(181.0), true), Some(Todo::Trace(..))));
        let won = b.day.won;
        b.gone("m", Ok(vec![Trade { id: "t".into(), slug: "m".into(), price: 0.41, shares: 10.0, at: T0 + 500, taker: true, void: true }]), at(181.0));
        // 10 were canceled, so their fee comes back too, and 20 were sold somewhere else.
        assert!((b.bets[0].shares - 27.19).abs() < 1e-9 && (b.bets[0].cost - cost * 27.19 / 57.19).abs() < 1e-9 && (b.day.won - won - 10.0 * 0.96 / 57.19).abs() < 1e-9);
        assert!(b.news.last().unwrap() == "Real money: Polymarket canceled 10 of your shares of Hornets." && b.log[0].text.contains("20 shares of Hornets aren’t in your Polymarket account"));
    }

    /* ---------- a year of bad days ---------- */
    struct Spot { id: String, s: Send, filled: f64, usd: f64, fee: f64, open: bool }
    /// A made-up exchange, honest about its books and awful at answering. Prices here are the bought side's.
    #[derive(Default)]
    struct There { l: Vec<Spot>, trades: Vec<Trade>, mail: Vec<(i64, Send)>, ask: f64, now: i64, /* what was held at each moment */ past: Vec<(i64, [f64; 2])>, /* how far behind their lists are */ lag: i64 }
    impl There {
        fn take(&mut self, k: usize, n: f64, p: f64) {
            let taker = self.l[k].s.life == Life::Now;
            let o = &mut self.l[k];
            let n = (n.min(o.s.shares - o.filled) * 100.0).round() / 100.0;
            if n <= 0.0 { return }
            (o.filled, o.usd) = (((o.filled + n) * 100.0).round() / 100.0, o.usd + n * p);
            if taker { o.fee = (o.filled * fee(0.0695, o.usd / o.filled) * 100.0).round() / 100.0 }
            if o.s.shares - o.filled < 0.005 { o.open = false }
            self.trades.insert(0, Trade { id: self.trades.len().to_string(), slug: o.s.slug.clone(), price: if o.s.long { p } else { 1.0 - p }, shares: n, at: self.now, taker, void: false });
        }
        fn see(&self, k: usize) -> Seen { let o = &self.l[k]; Seen { id: o.id.clone(), state: if o.open { Where::Waiting } else if o.s.shares - o.filled < 0.005 { Where::Filled } else { Where::Over }, filled: o.filled, usd: o.usd, fee: o.fee } }
        fn put(&mut self, s: &Send, r: &mut Rng) -> Seen {
            if let Some(k) = self.l.iter().position(|o| o.s.key == s.key) { assert_eq!(self.l[k].s, *s, "one name for two orders"); return self.see(k) }
            assert!(!self.l.iter().any(|o| o.open && o.s.slug == s.slug), "two orders at once in one market");
            let id = format!("x{}", self.l.len());
            if s.life != Life::Now && s.price >= self.ask - EPS { return Seen { id, state: Where::Refused("Someone already sells at that price.".into()), filled: 0.0, usd: 0.0, fee: 0.0 } }
            self.l.push(Spot { id, s: s.clone(), filled: 0.0, usd: 0.0, fee: 0.0, open: s.life != Life::Now });
            let k = self.l.len() - 1;
            if s.life == Life::Now {
                let (p, ok) = if s.buy { (self.ask, self.ask <= s.price + EPS) } else { (self.ask - 0.01, self.ask - 0.01 >= s.price - EPS) };
                if ok { self.take(k, if r.next() < 0.6 { 1e9 } else { (r.next() * 6000.0).round() / 100.0 }, p) }
                self.l[k].open = false;
            }
            self.see(k)
        }
        fn held(&self, slug: &str) -> f64 { self.l.iter().filter(|o| o.s.slug == slug).map(|o| if o.s.buy { o.filled } else { -o.filled }).sum() }
        /// What happened, for when a test fails.
        fn story(&self, a: &Real) -> String {
            let mut l: Vec<(i64, String)> = a.log.iter().map(|n| (n.at, n.text.clone())).chain(self.trades.iter().map(|t| (t.at, format!("    there: {} {} at {}", t.slug, t.shares, t.price)))).collect();
            l.sort_by_key(|x| x.0);
            let l = l.iter().map(|x| format!("{:.1} {}\n", (x.0 - T0) as f64 / 1000.0, x.1));
            l.chain(self.l.iter().map(|o| format!("{} {} {} {} {} at {}, {} done, open: {}\n", o.id, o.s.key, if o.s.buy { "buy" } else { "sell" }, o.s.slug, o.s.shares, o.s.price, o.filled, o.open))).chain(a.active().map(|o| format!("{o:?}\n"))).collect()
        }
        fn note(&mut self) { let h = [self.held("m"), self.held("n")]; self.past.push((self.now, h)) }
        fn whole(&self) -> (Whole, Vec<(String, f64, bool)>) {
            let h = self.past.iter().rev().find(|x| x.0 <= self.now - self.lag).map_or([0.0; 2], |x| x.1);
            (whole(&[("m", true, h[0]), ("n", false, h[1])]), vec![("m".into(), self.ask, false), ("n".into(), 1.0 - self.ask, false)])
        }
        fn list(&self, slug: &str, since: i64) -> Vec<Trade> { self.trades.iter().filter(|t| t.slug == slug && t.at >= since && t.at <= self.now - self.lag).cloned().collect() }
        /// Money that has left, or still can, because of what was bought and what's on its way.
        fn risk(&self) -> f64 { self.l.iter().filter(|o| o.s.buy).map(|o| o.usd + o.fee + if o.open { (o.s.shares - o.filled) * o.s.price } else { 0.0 }).sum::<f64>() + self.mail.iter().enumerate().filter(|(i, m)| !self.l.iter().any(|o| o.s.key == m.1.key) && !self.mail[..*i].iter().any(|x| x.1.key == m.1.key)).map(|(_, m)| m.1.shares * m.1.price).sum::<f64>() }
    }
    #[test]
    fn whatever_happens_the_books_agree() {
        let (mut bought, mut lost, mut crashes, mut found) = (0, 0, 0, 0);
        for seed in 0..std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(400) {
            let (mut r, mut x) = (Rng::new(seed), There { ask: 0.41, now: T0, ..There::default() });
            let mut a = ready();
            a.set_limits(Limits { risk: 400.0, order: 25.0, day: 100_000.0 }, at(0.0));
            let mut disk = again(&a);
            let (mut stopped, mut sold) = (None, false);
            for step in 0..260 {
                // The last stretch is calm: everything answers, nothing new is asked.
                let bad = step < 170;
                let c = Clock { now: x.now, pace: 1.0 };
                if bad && r.next() < 0.12 {
                    let (slug, long) = if r.next() < 0.5 { ("m", true) } else { ("n", false) };
                    let v = view(((x.ask - 0.01) * 100.0).round() / 100.0, x.ask);
                    let o = match a.bets.iter().find(|b| b.to.slug == slug) {
                        Some(b) if r.next() < 0.3 => { sold = true; Order::sell(format!("o{step}"), b, &v, c) }
                        _ => Order::buy(format!("o{step}"), to(slug, long), [How::Now, How::Line, How::Smart][r.below(3)], 2.0 + r.next() * 20.0, None, 0, &v, c),
                    };
                    if let Ok(mut o) = o { (o.shares, o.price) = ((o.shares * 100.0 + 1e-6).floor() / 100.0, (o.price * 100.0).round() / 100.0); if a.add(o, c).is_ok() { disk = again(&a) } }
                }
                if r.next() < 0.04 { let id = a.active().next().map(|o| o.id.clone()); if let Some(id) = id { a.leave(&id, "You took it out of the line.", c); disk = again(&a); } }
                if bad && r.next() < 0.01 { a.stop("You pressed Stop everything.", c); disk = again(&a); stopped = Some(x.l.iter().map(|o| o.s.key.clone()).chain(x.mail.iter().map(|m| m.1.key.clone())).collect::<BTreeSet<_>>()) }
                if bad && r.next() < 0.03 && stopped.take().is_some() { a.on = true; disk = again(&a) }
                if r.next() < 0.2 { x.ask = ((x.ask + [-0.01, 0.01][r.below(2)]).clamp(0.30, 0.50) * 100.0).round() / 100.0 }
                for k in 0..x.l.len() { if x.l[k].open && r.next() < 0.06 { let p = x.l[k].s.price; x.take(k, (r.next() * 3000.0).round() / 100.0, p) } else if bad && x.l[k].open && r.next() < 0.004 { x.l[k].open = false } }
                // What was on its way arrives.
                let due: Vec<Send> = { let now = x.now; let (d, l): (Vec<_>, Vec<_>) = x.mail.drain(..).partition(|m| m.0 <= now); x.mail = l; d.into_iter().map(|m| m.1).collect() };
                for s in due { if !x.l.iter().any(|o| o.s.key == s.key) { x.put(&s, &mut r); } }
                let trouble = bad && r.next() < 0.3;
                x.note();
                if r.next() < 0.1 { x.lag = if bad && r.next() < 0.5 { (r.next() * 30_000.0) as i64 } else { 0 } }
                if !bad { x.lag = 0 }
                let Some(t) = a.next(c, false) else { x.now += 400 + (r.next() * 4000.0) as i64; continue };
                match t {
                    Todo::Place(id, s) => {
                        let s = Send { price: (s.price * 100.0).round() / 100.0, shares: (s.shares * 100.0).round() / 100.0, ..s };
                        let Some(s) = a.sending(&id, s, c) else { continue };
                        disk = again(&a);
                        if !trouble { let v = x.put(&s, &mut r); a.answered(&id, Ok(v), c) } else {
                            match r.below(7) {
                                // Got there or not, and we die before knowing.
                                0 => { x.put(&s, &mut r); a = again(&disk); crashes += 1 }
                                1 => { a = again(&disk); crashes += 1 }
                                2 => { x.put(&s, &mut r); a.answered(&id, Err(Oops::Unknown), c); lost += 1 }
                                3 => { a.answered(&id, Err(Oops::Unknown), c); lost += 1 }
                                // Stuck on the way, and in later than anyone would think.
                                4 => { x.mail.push((x.now + (r.next() * 34_000.0) as i64, s)); a.answered(&id, Err(Oops::Unknown), c); lost += 1 }
                                5 => a.answered(&id, Err(Oops::Later), c),
                                _ => a.answered(&id, Err(Oops::No("No.".into())), c),
                            }
                        }
                    }
                    Todo::Look(id, i, _) => { let k = x.l.iter().position(|o| o.id == i); a.looked(&id, if trouble { Err(Oops::Later) } else { k.map(|k| x.see(k)).ok_or(Oops::No(String::new())) }, c) }
                    Todo::Cancel(id, i, _) => {
                        if trouble && r.next() < 0.5 { a.canceled(&id, Err(Oops::Unknown), c) } else {
                            // Bought a little more in the very moment it was leaving.
                            if let Some(k) = x.l.iter().position(|o| o.id == i && o.open) { if r.next() < 0.3 { let p = x.l[k].s.price; x.take(k, 3.0, p) } x.l[k].open = false }
                            a.canceled(&id, if trouble { Err(Oops::Unknown) } else { Ok(()) }, c)
                        }
                    }
                    Todo::Find(id, s, since) => {
                        let (w, p) = x.whole();
                        a.saw(w, &p, c);
                        let k = x.l.iter().position(|o| o.open && o.s.slug == s.slug && o.s.price == s.price && o.s.shares == s.shares);
                        let l = x.list(&s.slug, since);
                        found += 1;
                        a.found(&id, if trouble { Err(Oops::Later) } else { Ok((k.map(|k| x.see(k)), l)) }, c)
                    }
                    Todo::Plan(id) => { let v = view(((x.ask - 0.01) * 100.0).round() / 100.0, x.ask); let p = v.buy[r.below(2)].0; a.planned(&id, (!trouble).then_some(&v), (r.next() < 0.9).then_some(p), c) }
                    Todo::Trace(slug, _) => a.gone(&slug, Ok(vec![]), c),
                    Todo::Whole => { let (w, p) = x.whole(); if trouble { a.unseen(Oops::Later, c) } else { a.saw(w, &p, c) } }
                }
                if r.next() < 0.5 { disk = again(&a) }
                if bad && r.next() < 0.02 { a = again(&disk); crashes += 1 }
                x.now += (r.next() * 1500.0) as i64;
                // At every moment: never more than was agreed to, and everything that can still be lost is counted.
                for o in &a.orders { let n: f64 = x.l.iter().filter(|p| p.s.key.starts_with(&format!("wc-{}-", o.id))).map(|p| p.filled + if p.open { p.s.shares - p.filled } else { 0.0 }).sum(); assert!(n <= o.shares + 1e-6, "seed {seed}: {n} of {}", o.shares) }
                assert!(sold || x.risk() <= a.risk() + 0.02, "seed {seed} step {step}: {} there, {} here\n{}", x.risk(), a.risk(), x.story(&a));
                if let Some(l) = &stopped { assert!(x.l.iter().all(|o| !o.s.buy || l.contains(&o.s.key)), "seed {seed}: bought after a stop\n{}", x.story(&a)) }
            }
            // Time goes by. Everything ends, and ends the same here and there.
            for _ in 0..400 {
                x.now += 1500;
                x.note();
                let c = Clock { now: x.now, pace: 1.0 };
                let ids: Vec<String> = a.active().map(|o| o.id.clone()).collect();
                for id in ids { a.leave(&id, "The end.", c); }
                while let Some(t) = a.next(c, false) { match t {
                    Todo::Place(..) => panic!("seed {seed}: sent after everyone left"),
                    Todo::Look(id, i, _) => { let k = x.l.iter().position(|o| o.id == i); a.looked(&id, k.map(|k| x.see(k)).ok_or(Oops::No(String::new())), c) }
                    Todo::Cancel(id, i, _) => { if let Some(k) = x.l.iter().position(|o| o.id == i) { x.l[k].open = false } a.canceled(&id, Ok(()), c) }
                    Todo::Find(id, s, since) => { let (w, p) = x.whole(); a.saw(w, &p, c); let k = x.l.iter().position(|o| o.open && o.s.slug == s.slug && o.s.price == s.price && o.s.shares == s.shares); let l = x.list(&s.slug, since); a.found(&id, Ok((k.map(|k| x.see(k)), l)), c) }
                    Todo::Plan(id) => a.planned(&id, None, None, c),
                    Todo::Trace(slug, _) => a.gone(&slug, Ok(vec![]), c),
                    Todo::Whole => { let (w, p) = x.whole(); a.saw(w, &p, c) }
                } }
            }
            assert!(a.active().next().is_none() && a.theirs.is_empty(), "seed {seed}: {:?}\n{}", a.theirs, x.story(&a));
            for (slug, long) in [("m", true), ("n", false)] {
                let (here, there) = (a.bet(slug, long).map_or(0.0, |b| b.shares), x.held(slug));
                assert!((here - there).abs() < 0.006, "seed {seed}: {here} here, {there} there\n{}", x.story(&a));
                if !sold { let (c, d) = (a.bet(slug, long).map_or(0.0, |b| b.cost), x.l.iter().filter(|o| o.s.slug == slug).map(|o| o.usd + o.fee).sum::<f64>()); assert!((c - d).abs() < 0.05, "seed {seed}: cost {c} here, {d} there") }
                if there > EPS { bought += 1 }
            }
        }
        // Make sure the bad things really happened.
        assert!(bought > 200 && lost > 200 && crashes > 200 && found > 1000, "{bought} {lost} {crashes} {found}");
    }
    /// Buying, waiting, selling and winning, told as one bet with what the agent said.
    #[test]
    fn a_finished_bet_keeps_its_story() {
        let mut a = Real::practice(10_000.0, at(0.0));
        a.saw(Whole { cash: 10_000.0, ..Whole::default() }, &[], at(0.0));
        let mut o = buy(How::Now, 25.0, None, at(1.0));
        (o.by, o.why) = ("Claude".into(), "They are rested.".into());
        let (id, s) = sent(&mut a, o, at(1.0));
        a.answered(&id, Ok(seen("x", Where::Filled, s.shares, 0.41, 0.96)), at(2.0));
        // 10 more by waiting at 40¢. Right away they cost 41¢ and 1.68¢ of fee.
        let (id, _) = sent(&mut a, Order { shares: 10.0, ..buy(How::Line, 4.0, None, at(3.0)) }, at(3.0));
        a.answered(&id, Ok(seen("y", Where::Filled, 10.0, 0.40, 0.0)), at(4.0));
        let t = a.bets[0].tale.clone();
        assert!((t.shares, t.line, t.fee) == (67.19, 10.0, 0.96) && (t.spent - 57.19 * 0.41 - 0.96 - 4.0).abs() < 1e-9 && (t.saved - 0.2681).abs() < 1e-3 && t.said.len() == 1, "{t:?}");
        // It wins. A look with the money and without the shares doesn't make a high point.
        a.saw(Whole { cash: 10_039.27, ..Whole::default() }, &[], at(5.0));
        assert_eq!(a.history.money.len(), 1 + 1);
        a.saw(Whole { cash: 10_038.78, ..Whole::default() }, &[("m".into(), 1.0, true)], at(6.0));
        let p = &a.history.past[0];
        assert!(a.bets.is_empty() && a.history.n == 1 && p.paid == Some(1.0) && (p.tale.made() - (67.19 - t.spent)).abs() < 1e-9 && p.tale.said[0].why == "They are rested.", "{p:?}");
        assert!((a.history.money.last().unwrap().1 - 10_038.78).abs() < 1e-9 && a.history.fees == 0.96);
        // Bought right before a crash: the money is gone and we don't know of the shares yet. That's no fall.
        let (mut c, fall) = (again(&a), a.history.fall);
        c.saw(Whole { cash: 10_017.78, held: vec![Own { of: Held { slug: "z".into(), title: String::new(), pick: String::new(), long: true, shares: 50.0, cost: 21.0 }, free: 50.0 }], ..Whole::default() }, &[], at(7.0));
        assert_eq!(c.history.fall, fall);
        // Read back from disk, it's all there. A file from before has none of it, and still opens.
        assert!(again(&a).history.past[0].tale.said == p.tale.said && (again(&a).history.past[0].tale.made() - p.tale.made()).abs() < 1e-9);
        let mut v = serde_json::to_value(&a).unwrap();
        for k in ["history", "waited"] { v.as_object_mut().unwrap().remove(k); }
        for o in v["orders"].as_array_mut().unwrap() { for k in ["by", "why"] { o.as_object_mut().unwrap().remove(k); } }
        let mut b: Real = serde_json::from_value(v).unwrap();
        b.mend(10_000.0, at(9.0));
        assert!(b.history.before == Some(at(9.0).now) && b.history.fees == 0.96 && b.history.past.is_empty() && b.history.money[0].1 == 10_000.0 && !b.history.old());
    }
}
