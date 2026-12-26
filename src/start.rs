//! The price of a bet when its game started. Whoever keeps paying less than that is buying well, and it shows long before winning or losing says anything.
//! No network and no clock, so every case can be tested. Prices come from answers the app already had: see `Market::glance`.
use crate::{market::EPS, orders::{Clock, Target, cents}, results::{Dice, Past, Tale, Word, often}};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the app already knows about a market, without asking for anything.
#[derive(Clone, Copy, Debug)]
pub struct Glance { /* the long side, halfway between buyers and sellers. None: they're too far apart */ pub mid: Option<f64>, pub at: i64, /* when the exchange says the game starts */ pub start: i64, /* being played already, or over */ pub live: bool }
/// Why a bet has no price to compare with. It's left out and counted, and nobody makes a price up later.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Gap { During, Late, Early, Closed, Thin, Moved, Off, Other, Hand, Old }
impl Gap {
    /// The end of “2 bets …”.
    pub fn why(self) -> &'static str { match self {
        Gap::During => "bought after the game started", Gap::Late => "written down after the game started", Gap::Early => "sold before the game started", Gap::Closed => "had no price then, because Willcall was closed or couldn’t reach Polymarket", Gap::Thin => "had buyers and sellers too far apart to call it a price",
        Gap::Moved => "had a start that moved", Gap::Off => "ended at neither $0 nor $1, like a game that’s called off", Gap::Other => "had no game with a start", Gap::Hand => "written in by hand or from a list, so Willcall never saw a price", Gap::Old => "from before Willcall kept that price",
    } }
}
/// The last price before the game, for the side that was bought.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Kick { price: Option<f64>, /* when that was. Zero: never */ at: i64, gap: Option<Gap> }
/// Older than this when the game starts, in seconds, and it isn't the price it started at. Every bet is looked at once a minute.
const STALE: f64 = 300.0;
impl Kick {
    pub fn no(why: Gap) -> Kick { Kick { gap: Some(why), ..Kick::default() } }
    /// Some of it was bought when the game was already on.
    pub fn bought(&mut self, to: &Target, c: Clock) { if to.game && c.now >= to.start { self.gap.get_or_insert(Gap::During); } }
    /// One more look at the market. Once the game is on, the last look stays.
    pub fn see(&mut self, to: &Target, g: Option<Glance>) {
        let Some(g) = g.filter(|_| to.game) else { return };
        if (g.start - to.start).abs() > 60_000 { self.gap.get_or_insert(Gap::Moved); }
        else if !g.live && g.at < to.start && g.at >= self.at { (self.price, self.at) = (g.mid.map(|p| if to.long { p } else { crate::market::round(1.0 - p) }), g.at) }
    }
    /// The bet is over, so it has a price or a reason for not having one. `paid`: what a share paid, or None when it was sold.
    pub fn end(&mut self, to: &Target, paid: Option<f64>, c: Clock) {
        self.gap = if !to.game { Some(Gap::Other) } else if self.gap.is_some() { self.gap }
            else if paid.is_some_and(|p| (0.005..=0.995).contains(&p)) { Some(Gap::Off) }
            else if paid.is_none() && c.now < to.start { Some(Gap::Early) }
            else if !(Clock { now: to.start, ..c }).past(self.at, STALE) { self.price.is_none().then_some(Gap::Thin) } else { Some(Gap::Closed) };
    }
    pub fn price(&self) -> Option<f64> { self.price.filter(|_| self.gap.is_none()) }
    pub fn why(&self) -> Option<Gap> { if self.price().is_some() { None } else { self.gap.or(Some(Gap::Old)) } }
}
/// What a share cost, fee included.
fn each(t: &Tale) -> f64 { t.spent / t.shares }
/// “You paid 40¢ a share with the fee. It was 43¢ when the game started.”
pub fn told(t: &Tale, who: &str) -> Option<String> { t.kick.price().filter(|_| t.shares > EPS).map(|p| format!("{who} paid {} a share{}. It was {} when the game started.", cents(each(t)), if t.fee > 0.004 { " with the fee" } else { ", with no fee" }, cents(p))) }

/* ---------- better than the last price, or lucky? ---------- */
/// Games it takes before anyone can say. Decided on December 24, 2026, before looking at any account.
/// Winning or losing swings by about 50¢ a share, and the price before a game by about 3¢. So 20 games of this say as much as thousands of results,
/// and with fewer than 20 one big move decides the average.
pub const GAMES: usize = 20;
const DRAWS: usize = 4000;
#[derive(Clone, Debug, Default)]
pub struct Beat { pub games: usize, /* dollars a share under the price at the start, on average over games */ pub by: f64, /* how often chance does at least as well */ pub luck: f64, /* bets that aren't in it, and why */ pub left: Vec<(Gap, usize)> }
/// Every game counts once, whatever was bet on it: its bets move together, so they aren't separate proof.
/// The test: a coin for each game says if its price moved for or against them, by as much as it really did. If nobody knows anything, one is as likely as the other.
/// What they paid has the fee and the sellers' price in it, so someone who knows nothing starts behind. That's kind to luck, like the test of winning and losing.
pub fn beat(l: &[Past]) -> Beat {
    let (mut g, mut left) = (BTreeMap::<&str, (f64, f64)>::new(), BTreeMap::<Gap, usize>::new());
    for p in l.iter().filter(|p| p.tale.shares > EPS) {
        match p.tale.kick.price() { Some(x) => { let e = g.entry(p.event.as_str()).or_default(); *e = (e.0 + (x - each(&p.tale)) * p.tale.shares, e.1 + p.tale.shares); } None => *left.entry(p.tale.kick.why().unwrap_or(Gap::Old)).or_default() += 1 }
    }
    let d: Vec<f64> = g.values().map(|x| x.0 / x.1).collect();
    let (sum, mut dice) = (d.iter().sum::<f64>(), Dice::new(11));
    let n = (0..DRAWS).filter(|_| d.iter().map(|x| if dice.roll() < 0.5 { *x } else { -x }).sum::<f64>() >= sum - 1e-9).count();
    Beat { games: d.len(), by: if d.is_empty() { 0.0 } else { sum / d.len() as f64 }, luck: (n + 1) as f64 / (DRAWS + 1) as f64, left: left.into_iter().collect() }
}
fn some(n: usize, what: &str) -> String { format!("{n} {what}{}", if n == 1 { "" } else { "s" }) }
impl Beat {
    /// `tries`: how many accounts are being compared, as in `verdict`.
    pub fn word(&self, tries: usize) -> Word { if self.games < GAMES { Word::Early } else if self.by <= 0.0 { Word::Behind } else if 1.0 - (1.0 - self.luck).powi(tries.max(1) as i32) < 0.05 { Word::More } else { Word::Luck } }
    /// The average, or that there isn't one. `who`: You, or It.
    pub fn says(&self, who: &str) -> String {
        if self.games == 0 { return "No finished bet has a price from when its game started yet.".into() }
        let x = cents((self.by.abs() * 1000.0).round() / 1000.0);
        format!("On average over {}, {who} paid {}.", some(self.games, "game"), if x == "0¢" { "the same as the price when the game started".into() } else { format!("{x} a share {} than the price when the game started, fees included", if self.by > 0.0 { "less" } else { "more" }) })
    }
    /// And if that's luck.
    pub fn luck(&self, tries: usize) -> String {
        let how = format!("If a coin decides which way each price moves, it comes out this good {}.", often(self.luck));
        match self.word(tries) { Word::Early => format!("Too early to say if that’s luck: {} of the {GAMES} games it takes.", self.games), Word::Behind => "That isn’t buying better than the last price.".into(), Word::Luck => format!("Could be luck. {how}"), Word::More => format!("More than luck, so far. {how}") }
    }
    /// The bets that aren't in the average, out loud.
    pub fn out(&self) -> Option<String> {
        let n: usize = self.left.iter().map(|x| x.1).sum();
        (n > 0).then(|| format!("{} left out: {}.", if n == 1 { "One finished bet is".into() } else { format!("{n} finished bets are") }, self.left.iter().map(|(g, n)| format!("{n} {}", g.why())).collect::<Vec<_>>().join("; ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: i64 = 1_798_070_400_000;
    fn to(long: bool) -> Target { Target { cat: "nba".into(), league: "nba".into(), event: "g".into(), slug: "m".into(), title: "Hornets at Magic".into(), pick: String::new(), long, start: T, rate: 0.0695, tick: 0.01, game: true } }
    /// Minutes from the start.
    fn at(min: f64) -> Clock { Clock { now: T + (min * 60_000.0) as i64, pace: 1.0 } }
    fn look(min: f64, mid: Option<f64>) -> Option<Glance> { Some(Glance { mid, at: at(min).now, start: T, live: false }) }
    fn over(k: Kick, paid: Option<f64>, c: Clock) -> Result<f64, Gap> { let mut k = k; k.end(&to(true), paid, c); k.price().ok_or_else(|| k.why().unwrap()) }
    #[test]
    fn the_last_look_before_the_start_stays() {
        let mut k = Kick::default();
        for (m, p) in [(-60.0, 0.38), (-2.0, 0.42), (-1.0, 0.43), (0.0, 0.6), (5.0, 0.9), (-3.0, 0.1)] { k.see(&to(true), look(m, Some(p))) }
        assert_eq!((over(k, Some(1.0), at(150.0)), over(k, Some(0.0), at(150.0)), over(k, None, at(30.0))), (Ok(0.43), Ok(0.43), Ok(0.43)));
        // The other side of the same market.
        let mut s = Kick::default();
        s.see(&to(false), look(-1.0, Some(0.43)));
        s.end(&to(false), Some(1.0), at(150.0));
        assert_eq!(s.price(), Some(0.57));
        // On before its time: what's being played has another price.
        let mut e = Kick::default();
        e.see(&to(true), look(-3.0, Some(0.43)));
        e.see(&to(true), Some(Glance { mid: Some(0.7), at: at(-1.0).now, start: T, live: true }));
        assert_eq!(over(e, Some(1.0), at(150.0)), Ok(0.43));
    }
    #[test]
    fn every_hole_has_its_reason_and_no_price() {
        let seen = |min: f64, mid: Option<f64>| { let mut k = Kick::default(); k.see(&to(true), look(min, mid)); k };
        let good = seen(-1.0, Some(0.43));
        // Closed when it started, and never seen at all.
        assert_eq!((over(seen(-20.0, Some(0.43)), Some(1.0), at(150.0)), over(Kick::default(), Some(1.0), at(150.0))), (Err(Gap::Closed), Err(Gap::Closed)));
        // An older price doesn't stand in for one that isn't there.
        let mut thin = good;
        thin.see(&to(true), look(-0.5, None));
        assert_eq!(over(thin, Some(1.0), at(150.0)), Err(Gap::Thin));
        // Bought during the game, even when some of it was bought before.
        let (mut before, mut late) = (good, good);
        before.bought(&to(true), at(-0.1));
        late.bought(&to(true), at(10.0));
        assert_eq!((over(before, Some(1.0), at(150.0)), over(late, Some(1.0), at(150.0))), (Ok(0.43), Err(Gap::During)));
        // Moved by an hour, heard before or after. A few seconds aren't a move.
        for (by, r) in [(3_600_000, Err(Gap::Moved)), (-3_600_000, Err(Gap::Moved)), (30_000, Ok(0.43))] { let mut k = good; k.see(&to(true), Some(Glance { mid: Some(0.9), at: at(20.0).now, start: T + by, live: false })); assert_eq!(over(k, Some(1.0), at(150.0)), r) }
        assert_eq!((over(good, None, at(-0.5)), over(good, Some(0.5), at(150.0))), (Err(Gap::Early), Err(Gap::Off)));
        let mut k = good;
        k.end(&Target { game: false, ..to(true) }, Some(1.0), at(150.0));
        assert_eq!((k.price(), k.why(), Kick::default().why()), (None, Some(Gap::Other), Some(Gap::Old)));
        // What an old file has, and what comes back from ours.
        assert_eq!((serde_json::from_str::<Tale>("{\"shares\":1,\"spent\":1,\"fee\":0,\"back\":0,\"line\":0,\"saved\":0,\"said\":[]}").unwrap().kick, serde_json::from_str::<Kick>(&serde_json::to_string(&good).unwrap()).unwrap()), (Kick::default(), good));
    }
    fn bet(game: usize, shares: f64, paid: f64, start: Option<f64>) -> Past { Past { cat: "nba".into(), event: format!("g{game}"), slug: String::new(), title: String::new(), pick: String::new(), at: 0, end: 1, paid: Some(1.0), tale: Tale { shares, spent: shares * paid, fee: 1.0, kick: start.map_or(Kick::no(Gap::Moved), |p| Kick { price: Some(p), at: 1, gap: None }), ..Tale::default() } } }
    #[test]
    fn luck_is_called_luck_here_too() {
        let l = |n: usize, good: usize| (0..n).map(|i| bet(i, 100.0, 0.40, Some(if i < good { 0.43 } else { 0.37 }))).collect::<Vec<_>>();
        // 19 of 19 is still too early. 20 of 20 isn't luck: 1 in a million.
        assert_eq!((beat(&l(19, 19)).word(1), beat(&l(20, 20)).word(1), beat(&l(20, 10)).word(1)), (Word::Early, Word::More, Word::Behind));
        // 12 of 20 heads or better: 25.2 in 100. 15 of 20: 2.1 in 100, and as the best of ten that isn't rare.
        let (a, b) = (beat(&l(20, 12)), beat(&l(20, 15)));
        assert!((a.luck - 0.252).abs() < 0.03 && a.word(1) == Word::Luck && (a.by - 0.006).abs() < 1e-9, "{a:?}");
        assert!((b.luck - 0.021).abs() < 0.01 && b.word(1) == Word::More && b.word(10) == Word::Luck, "{b:?}");
    }
    #[test]
    fn a_game_counts_once_and_holes_are_counted() {
        // 200 bets on 5 games are 5 games.
        let b = beat(&(0..200).map(|i| bet(i % 5, 10.0, 0.40, Some(0.45))).collect::<Vec<_>>());
        assert_eq!((b.games, b.word(1)), (5, Word::Early));
        // Two prices in one game: 300 shares 2¢ better and 100 shares 2¢ worse are 1¢ better. The next game counts as much as that one.
        let b = beat(&[bet(1, 300.0, 0.40, Some(0.42)), bet(1, 100.0, 0.44, Some(0.42)), bet(2, 5.0, 0.40, Some(0.43)), bet(3, 5.0, 0.40, None)]);
        assert!((b.by - 0.02).abs() < 1e-9 && b.left == vec![(Gap::Moved, 1)], "{b:?}");
        assert_eq!((b.says("you").as_str(), b.out().as_deref()), ("On average over 2 games, you paid 2¢ a share less than the price when the game started, fees included.", Some("One finished bet is left out: 1 had a start that moved.")));
        assert_eq!(told(&bet(1, 100.0, 0.4, Some(0.43)).tale, "You").as_deref(), Some("You paid 40¢ a share with the fee. It was 43¢ when the game started."));
    }
}
