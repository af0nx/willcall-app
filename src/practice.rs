//! The practice account: made-up money in the real market. It answers the same questions as the exchange, so practicing runs the very same code as betting.
//! All this file ever does with the outside world is read public prices. Nothing here can send an order anywhere.
use crate::{exchange::*, market::{EPS, Market, View, lock}, office, orders::{Clock, fee}, time};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// What everyone starts with.
pub const START: f64 = 10_000.0;
const FILE: &str = "practice.json";
/// Longer than this without looking, in seconds, and nobody can say who traded with whom.
const BLINK: f64 = 60.0;

/// One order, the way an exchange would know it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Spot {
    id: String, send: Send, state: Where, filled: f64, usd: f64, fee: f64,
    /* others waiting at a better price, and before us at ours */ better: f64, level: f64, /* for sale at our price or less, already counted */ took: f64, /* shares ever traded there, and when we last looked */ traded: f64, at: i64,
    /* when it got in line, and if we've seen the line since */ #[serde(default)] since: i64, #[serde(default)] seen: bool, /* how many were before us when it got there */ #[serde(default)] first: f64,
}
impl Spot {
    fn left(&self) -> f64 { (self.send.shares - self.filled).max(0.0) }
    fn waits(&self) -> bool { self.state == Where::Waiting }
    fn says(&self) -> Seen { Seen { id: self.id.clone(), state: self.state.clone(), filled: self.filled, usd: self.usd, fee: self.fee } }
}
/// The whole account, with no network and no clock of its own, so every case can be tested.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Till { cash: f64, n: u64, spots: Vec<Spot>, held: Vec<Held> }
fn whole(x: f64) -> f64 { (x * 100.0 + 1e-6).floor() / 100.0 }

impl Till {
    pub fn new() -> Till { Till { cash: START, n: 0, spots: vec![], held: vec![] } }
    fn tied(&self) -> f64 { self.spots.iter().filter(|o| o.waits()).map(|o| o.left() * o.send.price).sum() }
    fn has(&self, slug: &str, long: bool) -> f64 { self.held.iter().filter(|h| h.slug == slug && h.long == long).map(|h| h.shares).sum() }
    /// Why this order can't go in.
    fn refuse(&self, s: &Send, rate: f64, v: &View) -> Option<&'static str> {
        if !v.open { return Some("The market is closed right now.") }
        if !s.buy { return (s.shares > self.has(&s.slug, s.long) + EPS).then_some("You don’t have that many shares.") }
        if self.has(&s.slug, !s.long) > EPS { return Some("You have the other side of this market.") }
        let now = s.life == Life::Now;
        if s.shares * (s.price + if now { fee(rate, s.price) } else { 0.0 }) > self.cash - self.tied() + 0.01 { return Some("There isn’t enough practice money left.") }
        (!now && v.sell.first().is_some_and(|x| x.0 <= s.price + EPS)).then_some("Someone already sells at that price, so it would have bought right away instead of waiting.")
    }
    /// A new order. The same name twice is the same order.
    pub fn put(&mut self, s: &Send, rate: f64, v: &View, c: Clock) -> Seen {
        if let Some(o) = self.spots.iter().find(|o| o.send.key == s.key) { return o.says() }
        self.n += 1;
        let at = |f: &dyn Fn(f64) -> bool| View::sum(&v.buy, f);
        let state = match self.refuse(s, rate, v) { Some(w) => Where::Refused(w.into()), None => Where::Waiting };
        let o = Spot { id: format!("p{}", self.n), send: s.clone(), filled: 0.0, usd: 0.0, fee: 0.0, better: at(&|p| p > s.price + EPS), level: at(&|p| (p - s.price).abs() < EPS), took: 0.0, traded: v.traded, at: c.now, since: c.now, seen: !c.past(v.at, 1.5), first: at(&|p| p > s.price - EPS), state };
        self.spots.insert(0, o);
        if self.spots[0].waits() && s.life == Life::Now {
            // Take what's there, from the best price on, and drop the rest.
            let mut exact = 0.0;
            for &(p, q) in if s.buy { &v.sell } else { &v.buy } {
                if self.spots[0].left() < EPS || if s.buy { p > s.price + EPS } else { p < s.price - EPS } { break }
                let n = whole(q.min(self.spots[0].left()));
                exact += n * fee(rate, p);
                self.fill(0, n, p);
            }
            let fee = (exact * 100.0).round() / 100.0;
            (self.spots[0].fee, self.cash) = (fee, self.cash - fee);
            if self.spots[0].waits() { self.spots[0].state = Where::Over }
        }
        let mut old = 0;
        self.spots.retain(|o| o.waits() || { old += 1; old <= 100 });
        self.spots[0].says()
    }
    fn fill(&mut self, k: usize, n: f64, p: f64) {
        if n < EPS { return }
        let o = &mut self.spots[k];
        (o.filled, o.usd) = (o.filled + n, o.usd + n * p);
        if o.left() < EPS { (o.filled, o.state) = (o.send.shares, Where::Filled) }
        let s = &o.send;
        self.cash += if s.buy { -n * p } else { n * p };
        let i = self.held.iter().position(|h| h.slug == s.slug && h.long == s.long).unwrap_or_else(|| { self.held.push(Held { slug: s.slug.clone(), title: s.slug.clone(), pick: String::new(), long: s.long, shares: 0.0, cost: 0.0 }); self.held.len() - 1 });
        let h = &mut self.held[i];
        if s.buy { (h.shares, h.cost) = (h.shares + n, h.cost + n * p) } else { h.cost *= 1.0 - (n / h.shares).min(1.0); h.shares -= n }
        self.held.retain(|h| h.shares > EPS);
    }
    /// What happened to an order in line since we last looked. We only see prices and totals, so where that leaves doubt, the order isn't filled.
    fn watch(&mut self, k: usize, v: &View, c: Clock) {
        let o = &mut self.spots[k];
        let Life::Until(ends) = o.send.life else { return };
        if !o.waits() { return }
        // The clock went back. What was written with the other one says nothing about now.
        if o.since > c.now { o.since = c.now }
        if o.at > c.now { o.at = 0 }
        if c.now >= ends { o.state = Where::Over; return }
        // Prices come as copies, up to half a minute old. One from before we got in line says nothing about us, and we start counting trades at the first one after.
        if !v.open || (!o.seen && v.at <= o.since) { return }
        let p = o.send.price;
        let (moved, watched) = (if o.seen { (v.traded - o.traded).max(0.0) } else { 0.0 }, !c.past(o.at, BLINK));
        if !o.seen { (o.seen, o.better, o.level) = (true, View::sum(&v.buy, |x| x > p + EPS), View::sum(&v.buy, |x| (x - p).abs() < EPS)); o.first = o.better + o.level }
        let mut n = 0.0;
        if moved > EPS && let Some(last) = v.last {
            // Someone sold for less than we offer. They would have sold to us first.
            if last < p - EPS { n = moved }
            // Sold at our price: first to everyone before us. We know that about the last trade. Of the others since our last look, half could be people buying from the sellers.
            else if last < p + EPS && watched { let sold = v.size.min(moved) + (moved - v.size).max(0.0) / 2.0; let here = (sold - o.better).max(0.0); n = (here - o.level).max(0.0); o.level = (o.level - here).max(0.0) }
        }
        // For sale at our price: that would have been a trade with us. Each share counts once.
        let offered = View::sum(&v.sell, |x| x <= p + EPS);
        n += (offered - o.took).max(0.0);
        // People before us can leave. Whoever comes to our price later is behind us.
        o.level = o.level.min(View::sum(&v.buy, |x| (x - p).abs() < EPS));
        (o.better, o.took, o.traded, o.at) = (View::sum(&v.buy, |x| x > p + EPS), offered, v.traded, c.now);
        let n = whole(n.min(o.left()));
        self.fill(k, n, p);
    }
    /// Look at one order again. The practice account and the lab both come through here.
    pub fn look(&mut self, id: &str, v: &View, c: Clock) -> Option<Seen> { let k = self.spots.iter().position(|o| o.id == id)?; self.watch(k, v, c); Some(self.spots[k].says()) }
    /// Every order again, one by one. Did one get everything it wanted?
    pub fn look_all(&mut self, v: &View, c: Clock) -> bool { (0..self.spots.len()).for_each(|k| self.watch(k, v, c)); self.spots.iter().any(|o| o.state == Where::Filled) }
    /// This one order by itself, to see what would have happened to it.
    pub fn alone(&self, id: &str) -> Till { Till { spots: self.spots.iter().filter(|o| o.id == id).cloned().collect(), ..self.clone() } }
    pub fn cancel(&mut self, id: &str) { for o in &mut self.spots { if o.id == id && o.waits() { o.state = Where::Over } } }
    /// The market ended, and a share of its long side pays this.
    fn settle(&mut self, slug: &str, v: f64) {
        self.cash += self.held.iter().filter(|h| h.slug == slug).map(|h| h.shares * if h.long { v } else { 1.0 - v }).sum::<f64>();
        self.held.retain(|h| h.slug != slug);
        for o in &mut self.spots { if o.send.slug == slug && o.waits() { o.state = Where::Over } }
    }
    pub fn whole(&self) -> Whole {
        let tied = self.tied();
        // Rounded like every other amount, so what a bet made and what's left add up to the cent. The hundredth `refuse` forgives covers it.
        Whole { cash: ((self.cash - tied) * 100.0).round().max(0.0) / 100.0, tied, held: self.held.iter().map(|h| Own { of: h.clone(), free: h.shares }).collect() }
    }
}

pub struct Practice { m: Market, /* its own file */ file: String, till: Mutex<Till> }
impl Practice {
    /// `folder`: empty for the person's own account, or the folder of one agent.
    pub fn open(m: Market, folder: &str) -> Result<Practice, String> { let file = format!("{folder}{FILE}"); Ok(Practice { m, till: Mutex::new(office::read(&file)?.unwrap_or_else(Till::new)), file }) }
    fn clock(&self) -> Clock { Clock { now: time::now(), pace: self.m.pace } }
    /// Nothing counts until it's on disk, like at an exchange.
    fn change<T>(&self, f: impl FnOnce(&mut Till) -> T) -> Said<T> {
        let mut t = lock(&self.till);
        let mut new = t.clone();
        let r = f(&mut new);
        if new != *t {
            let b = serde_json::to_vec(&new).map_err(|_| Oops::Later)?;
            tokio::task::block_in_place(|| office::write(&self.file, &b)).map_err(|_| Oops::Later)?;
            *t = new;
        }
        Ok(r)
    }
    pub async fn place(&self, s: &Send, rate: f64) -> Said<Seen> { let v = self.m.now(&s.slug, 1.0).await.map_err(|_| Oops::Later)?.view(s.long); self.change(|t| t.put(s, rate, &v, self.clock())) }
    pub async fn look(&self, id: &str, s: &Send) -> Said<Seen> {
        let late = matches!(s.life, Life::Until(t) if time::now() >= t);
        let v = if late { View::default() } else { self.m.peek(&s.slug, 2.5).await.and_then(Result::ok).ok_or(Oops::Later)?.view(s.long) };
        self.change(|t| t.look(id, &v, self.clock()))?.ok_or(Oops::No("There’s no such order.".into()))
    }
    pub fn find(&self, s: &Send) -> Option<Seen> { lock(&self.till).spots.iter().find(|o| o.send.key == s.key).map(Spot::says) }
    pub fn cancel(&self, id: &str) -> Said<()> { self.change(|t| t.cancel(id)) }
    /// Shares that go before this order, now and when it got in line.
    pub fn ahead(&self, id: &str) -> Option<(f64, f64)> { lock(&self.till).spots.iter().find(|o| o.id == id && o.waits()).map(|o| (o.better + o.level, o.first.max(o.better + o.level))) }
    pub async fn whole(&self) -> Said<Whole> {
        let l: Vec<String> = lock(&self.till).held.iter().map(|h| h.slug.clone()).collect();
        // All at once, so an account with bets everywhere doesn't stand still while they come one by one.
        let mut set = tokio::task::JoinSet::new();
        for slug in l { let m = self.m.clone(); set.spawn(async move { let w = m.worth(&slug).await; (slug, w) }); }
        for (slug, w) in set.join_all().await {
            if let Some((v, true)) = w { self.change(|t| t.settle(&slug, v))? }
        }
        Ok(lock(&self.till).whole())
    }
    /// All of it back to the start.
    pub fn reset(&self) -> Said<()> { self.change(|t| *t = Till::new()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::money;
    fn at(s: f64) -> Clock { Clock { now: 1_798_045_200_000 + (s * 1000.0) as i64, pace: 1.0 } }
    fn send(key: &str, buy: bool, shares: f64, price: f64, wait: bool) -> Send { Send { key: key.into(), slug: "m".into(), long: true, buy, shares, price, life: if wait { Life::Until(at(3600.0).now) } else { Life::Now }, human: true } }
    /// 500 wait at 39¢ and 900 at 38¢. 300 are for sale at 40¢ and 1,000 at 41¢.
    fn view() -> View { View { buy: vec![(0.39, 500.0), (0.38, 900.0)], sell: vec![(0.40, 300.0), (0.41, 1000.0)], last: Some(0.40), size: 1e9, traded: 1000.0, open: true, at: 0 } }
    fn near(a: f64, b: f64) -> bool { (a - b).abs() < 1e-6 }

    #[test]
    fn buying_takes_what_is_there_and_pays_the_fee() {
        let mut t = Till::new();
        // 300 at 40¢ and 100 at 41¢: $161. The fee is 0.0695 × (300 × 0.24 + 100 × 0.2419) = $6.685, so $6.69.
        let o = t.put(&send("a", true, 400.0, 0.41, false), 0.0695, &view(), at(0.0));
        assert!(o.state == Where::Filled && o.filled == 400.0 && near(o.usd, 161.0) && near(o.fee, 6.69), "{o:?}");
        assert!(near(t.cash, START - 167.69) && near(t.has("m", true), 400.0));
        // The same name again is the same order.
        assert_eq!((t.put(&send("a", true, 400.0, 0.41, false), 0.0695, &view(), at(1.0)), t.held.len()), (o, 1));
        // Nobody sells the rest at that price: it's dropped.
        let o = t.put(&send("b", true, 500.0, 0.40, false), 0.0695, &view(), at(1.0));
        assert!(o.state == Where::Over && o.filled == 300.0, "{o:?}");
        // Selling goes to whoever pays most.
        let o = t.put(&send("c", false, 600.0, 0.38, false), 0.0695, &view(), at(2.0));
        assert!(o.state == Where::Filled && near(o.usd, 500.0 * 0.39 + 100.0 * 0.38) && near(t.has("m", true), 100.0));
        // It ends. A winning share pays $1, and a losing one nothing.
        let (cash, mut lost) = (t.cash, t.clone());
        t.settle("m", 1.0);
        lost.settle("m", 0.0);
        assert!(near(t.cash, cash + 100.0) && near(lost.cash, cash) && t.held.is_empty() && lost.held.is_empty());
    }
    #[test]
    fn what_a_bet_made_and_what_is_left_add_up() {
        // 46.83 shares at 40¢: $18.732, and a fee of $0.78. If they win, $27.318 more. That's $27.32 on the ticket, so it's $10,027.32 in the account.
        let (mut t, s) = (Till::new(), Send { shares: 46.83, ..send("a", true, 1.0, 0.40, false) });
        let o = t.put(&s, 0.0695, &view(), at(0.0));
        let cost = o.usd + o.fee;
        let left = t.whole().cash;
        assert_eq!((money(cost), money(left)), ("$19.51".into(), "$9,980.49".into()));
        // All of it can be spent, down to the cent on the page.
        assert!(t.refuse(&Send { shares: left / 0.39, ..send("b", true, 1.0, 0.39, true) }, 0.0695, &view()).is_none());
        t.settle("m", 1.0);
        assert_eq!((money(o.filled - cost), money(t.whole().cash)), ("$27.32".into(), "$10,027.32".into()));
    }
    #[test]
    fn what_it_refuses() {
        let mut t = Till::new();
        let mut no = |s: Send, v: View| match t.put(&s, 0.0695, &v, at(0.0)).state { Where::Refused(w) => w, x => panic!("{x:?}") };
        assert!(no(send("a", true, 100.0, 0.40, true), view()).contains("already sells"));
        assert!(no(send("b", true, 30_000.0, 0.39, true), view()).contains("enough practice money"));
        assert!(no(send("c", false, 1.0, 0.39, false), view()).contains("that many shares"));
        assert!(no(send("d", true, 1.0, 0.41, false), View { open: false, ..view() }).contains("closed"));
        assert!(t.cash == START && t.held.is_empty() && t.tied() == 0.0);
        // Money promised to an order in line can't be spent twice.
        t.put(&send("e", true, 20_000.0, 0.39, true), 0.0695, &view(), at(0.0));
        assert!(near(t.tied(), 7800.0) && near(t.whole().cash, 2200.0) && matches!(t.put(&send("f", true, 6000.0, 0.41, false), 0.0695, &view(), at(0.0)).state, Where::Refused(_)));
        t.cancel("p5");
        assert!(t.tied() == 0.0 && t.whole().cash == START);
        // The other side of something held.
        t.put(&send("g", true, 10.0, 0.41, false), 0.0695, &view(), at(1.0));
        assert!(matches!(t.put(&Send { long: false, ..send("h", true, 10.0, 0.62, false) }, 0.0695, &view(), at(1.0)).state, Where::Refused(w) if w.contains("other side")));
    }
    #[test]
    fn the_line_moves_one_share_at_a_time() {
        let mut t = Till::new();
        t.put(&send("a", true, 100.0, 0.39, true), 0.0695, &view(), at(0.0));
        let mut look = |s: f64, v: View| { t.watch(0, &View { at: at(s).now, ..v }, at(s)); (t.spots[0].filled, t.spots[0].level) };
        // Nothing traded. Then 200 sold at our price: 300 are still before us, even when more people come.
        assert_eq!(look(5.0, view()), (0.0, 500.0));
        assert_eq!(look(10.0, View { buy: vec![(0.39, 700.0)], last: Some(0.39), traded: 1200.0, ..view() }), (0.0, 300.0));
        // Bought from the sellers: that isn't our line.
        assert_eq!(look(15.0, View { buy: vec![(0.39, 700.0)], traded: 1900.0, ..view() }), (0.0, 300.0));
        // Half of them leave: whoever is left at our price is all that can be before us.
        assert_eq!(look(20.0, View { buy: vec![(0.39, 150.0)], traded: 1900.0, ..view() }), (0.0, 150.0));
        // 210 sold: 150 to them and 60 to us.
        assert_eq!(look(25.0, View { buy: vec![(0.39, 50.0)], last: Some(0.39), traded: 2110.0, ..view() }), (60.0, 0.0));
        // Someone better comes first: 30 sold go to them.
        look(30.0, View { buy: vec![(0.395, 30.0), (0.39, 50.0)], last: Some(0.39), traded: 2110.0, ..view() });
        assert_eq!(look(35.0, View { buy: vec![(0.39, 50.0)], last: Some(0.39), traded: 2140.0, ..view() }).0, 60.0);
        // 25 offered at our price are ours, and only once.
        let v = View { sell: vec![(0.39, 25.0), (0.40, 300.0)], last: Some(0.39), traded: 2140.0, ..view() };
        assert_eq!((look(40.0, v.clone()).0, look(45.0, v).0), (85.0, 85.0));
        // A trade under our price can only happen after everyone at ours.
        assert_eq!(look(50.0, View { last: Some(0.37), traded: 3000.0, ..view() }).0, 100.0);
        assert!(t.spots[0].state == Where::Filled && near(t.cash, START - 39.0) && t.spots[0].fee == 0.0 && near(t.has("m", true), 100.0));
    }
    #[test]
    fn nobody_watching_is_no_reason_to_win() {
        let mut t = Till::new();
        t.put(&send("a", true, 100.0, 0.39, true), 0.0695, &view(), at(0.0));
        let b = t.clone();
        // Closed for ten minutes. Trades at our price may have come from anywhere in that time.
        t.watch(0, &View { at: at(1.0).now, ..view() }, at(1.0));
        t.watch(0, &View { last: Some(0.39), traded: 90_000.0, ..view() }, at(600.0));
        assert_eq!(t.spots[0].filled, 0.0);
        // A price under ours says it went through.
        t.watch(0, &View { last: Some(0.35), traded: 91_000.0, ..view() }, at(1200.0));
        assert_eq!(t.spots[0].filled, 100.0);
        // Once its time is up it's over, whatever the price did since.
        let mut t = b;
        t.watch(0, &View { last: Some(0.05), traded: 99_000.0, ..view() }, at(3600.0));
        assert!(t.spots[0].filled == 0.0 && t.spots[0].state == Where::Over && t.cash == START);
    }
    #[test]
    fn old_copies_of_the_line_prove_nothing() {
        let see = |t: &mut Till, made: f64, s: f64, v: View| { t.watch(0, &View { at: at(made).now, ..v }, at(s)); (t.spots[0].filled, t.spots[0].level) };
        let sold = |traded: f64, size: f64| View { last: Some(0.39), traded, size, ..view() };
        // In line at 20 seconds, with a copy made at 0.
        let mut t = Till::new();
        t.put(&send("a", true, 100.0, 0.39, true), 0.0695, &View { at: at(0.0).now, ..view() }, at(20.0));
        // The same copy again, and then the first one after. 5,000 were sold in between, but some of that was before we came.
        assert_eq!(see(&mut t, 0.0, 25.0, sold(1000.0, 10.0)), (0.0, 500.0));
        assert_eq!(see(&mut t, 30.0, 31.0, View { buy: vec![(0.39, 620.0)], ..sold(6000.0, 10.0) }), (0.0, 620.0));
        // From here on it counts: the last trade, and half of the others. 20 + 400 / 2 = 220.
        assert_eq!(see(&mut t, 60.0, 61.0, View { buy: vec![(0.39, 900.0)], ..sold(6420.0, 20.0) }), (0.0, 400.0));
        assert_eq!(see(&mut t, 90.0, 91.0, View { buy: vec![(0.39, 900.0)], ..sold(7280.0, 20.0) }), (40.0, 0.0));
        // Someone who sells at our price sells to us, even in the first copy.
        let mut t = Till::new();
        t.put(&send("a", true, 100.0, 0.39, true), 0.0695, &View { at: at(0.0).now, ..view() }, at(20.0));
        assert_eq!(see(&mut t, 30.0, 31.0, View { sell: vec![(0.38, 60.0)], ..view() }).0, 60.0);
    }
    /// Thousands of small orders of every kind: every cent that left is in a share or a fee, and nobody gets richer by rounding.
    #[test]
    fn no_money_comes_from_nowhere() {
        for seed in 1..40 {
            let (mut d, mut t) = (crate::results::Dice::new(seed), Till::new());
            for i in 0..300 {
                let (n, wait, buy) = ((d.roll() * 300.0).floor() / 100.0 + 0.01, d.roll() < 0.3, d.roll() < 0.6);
                let v = View { at: at(i as f64).now, traded: 1000.0 + 400.0 * i as f64, last: Some(0.39), ..view() };
                let s = send(&i.to_string(), buy, if buy { n } else { n.min(t.has("m", true)) }, if wait { 0.39 } else if buy { 0.41 } else { 0.38 }, buy && wait);
                if s.shares > EPS { t.put(&s, 0.0695, &v, at(i as f64)); }
                if d.roll() < 0.2 && let Some(id) = t.spots.first().map(|o| o.id.clone()) { t.cancel(&id) }
                t.look_all(&v, at(i as f64));
                assert!(t.cash > -0.011 && t.tied() <= t.cash + 0.011 && t.has("m", true) > -EPS);
            }
            assert!(t.spots.iter().all(|o| o.filled <= o.send.shares + EPS && o.fee >= 0.0));
            // Nobody buys under 39¢ or sells over it here, so at that price there is never more than there was.
            assert!(t.cash + 0.39 * t.has("m", true) <= START + 1e-6, "{seed}: {}", t.cash);
        }
    }
    /// This file may read prices and nothing else.
    #[test]
    fn practice_has_no_way_out() {
        let code = include_str!("practice.rs").split("#[cfg(test)]").next().unwrap();
        for word in ["reqwest", "polymarket::", "vault", "Secret", "http", "Us::", ".post("] { assert!(!code.contains(word), "practice.rs mentions {word}") }
    }
}
