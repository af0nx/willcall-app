//! What became of every practice bet, and whether that's more than luck. No network and no clock, so every case can be tested.
use crate::{market::EPS, orders::{Clock, count}, start::Kick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What an agent wrote when it bought or sold. Its words, never ours.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Said { pub by: String, pub why: String, pub sold: bool }
/// Everything that went into one bet and came out of it, from the first share to the last.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Tale { pub shares: f64, /* fees included */ pub spent: f64, /* of buying and of selling */ pub fee: f64, /* after the fee */ pub back: f64, /* shares that came by waiting in line */ pub line: f64, /* paid less than right away on those */ pub saved: f64, pub said: Vec<Said>, /* the price when the game started */ #[serde(default)] pub kick: Kick }
impl Tale {
    pub fn made(&self) -> f64 { self.back - self.spent }
    pub fn say(&mut self, by: &str, why: &str, sold: bool) { if !by.is_empty() && self.said.len() < 10 { self.said.push(Said { by: by.into(), why: why.into(), sold }) } }
}
/// A bet that's over.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Past { pub cat: String, pub event: String, pub slug: String, pub title: String, pub pick: String, pub at: i64, pub end: i64, /* what a share paid at the end. None: sold before */ pub paid: Option<f64>, #[serde(flatten)] pub tale: Tale }
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct History {
    /// Zero in files from before there was a history.
    pub v: u32, /* bets that ended before this aren't in it */ pub before: Option<i64>, /* oldest first */ pub past: Vec<Past>, /* how many there ever were */ pub n: usize, pub fees: f64,
    /// All the money, every ten minutes or so, and its biggest fall from a high point.
    pub money: Vec<(i64, f64)>, pub top: f64, pub fall: f64,
}
/// The oldest leave after this many bets. The file is written again at every change, so it can't grow forever.
const KEEP: usize = 2000;
impl History {
    pub fn new(at: i64, cash: f64) -> History { History { v: 1, money: vec![(at, cash)], top: cash, ..History::default() } }
    pub fn old(&self) -> bool { self.v == 0 }
    pub fn end(&mut self, p: Past) { self.n += 1; self.past.push(p); if self.past.len() > KEEP { self.past.remove(0); } }
    pub fn worth(&mut self, x: f64, c: Clock) {
        self.top = self.top.max(x);
        self.fall = self.fall.max(self.top - x);
        let k = self.money.len();
        // The last point moves until it's ten minutes from the one before. The first one stays.
        if k > 1 && !c.past(self.money[k - 2].0, 600.0) { self.money[k - 1] = (c.now, x) } else { self.money.push((c.now, x)) }
        if self.money.len() > 400 { let (mut i, last) = (0, self.money.len()); self.money.retain(|_| { i += 1; i % 2 == 1 || i == last }) }
    }
}

/* ---------- luck ---------- */
/// Games that have to be over before anyone can say anything. Ten bets on one game are one game.
pub const ENOUGH: usize = 50;
const DRAWS: usize = 4000;
/// The same every time, so the page doesn't change its mind when it's loaded again.
pub struct Dice(u64);
impl Dice { pub fn new(seed: u64) -> Dice { Dice(seed) } pub fn roll(&mut self) -> f64 { self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 } }
fn games(l: &[Past]) -> BTreeMap<&str, Vec<&Past>> { let mut m = BTreeMap::<_, Vec<_>>::new(); for p in l { m.entry(p.event.as_str()).or_default().push(p) } m }
/// The bets on one game: shares, the chance, and whether they win when the chance doesn't come. With both sides of a market in it exactly one of them wins,
/// at the chance between what both cost. Two that win together, or lose together, would make luck look different from what it is.
fn sides(l: &[&Past]) -> Vec<(f64, f64, bool)> {
    let l: Vec<_> = l.iter().filter(|p| p.tale.shares > EPS).map(|p| (p, p.tale.shares, p.tale.spent / p.tale.shares)).collect();
    l.iter().map(|(p, n, each)| {
        let same: Vec<_> = l.iter().filter(|x| !p.slug.is_empty() && x.0.slug == p.slug).collect();
        let one = same.first().map_or(p.pick.as_str(), |x| x.0.pick.as_str());
        if same.iter().all(|x| x.0.pick == one) { return (*n, *each, false) }
        let (sum, all) = same.iter().fold((0.0, 0.0), |m, x| (m.0 + x.1 * if x.0.pick == one { x.2 } else { 1.0 - x.2 }, m.1 + x.1));
        (*n, sum / all, p.pick != one)
    }).collect()
}
/// What the same bets would have paid people who pick at random, sorted. Every price is taken as the true chance with its fee in it, which is kind to luck,
/// and bets on one game win or lose together, because they aren't separate proof of anything.
pub fn random(l: &[Past]) -> Vec<f64> {
    let (g, mut dice) = (games(l), Dice(7));
    let g: Vec<Vec<(f64, f64, bool)>> = g.values().map(|v| sides(v)).collect();
    let mut out: Vec<f64> = (0..DRAWS).map(|_| g.iter().map(|b| { let x = dice.roll(); b.iter().map(|b| if (x < b.1) != b.2 { b.0 } else { 0.0 }).sum::<f64>() }).sum()).collect();
    out.sort_by(f64::total_cmp);
    out
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word { /* too few games to say anything */ Early, Behind, /* ahead, and luck could explain it */ Luck, /* ahead, and it's probably not only luck */ More }
#[derive(Clone, Copy, Debug)]
pub struct Verdict { pub games: usize, /* how often picking at random does at least as well */ pub luck: f64, pub word: Word }
/// `down`: what open bets are losing. It counts, or an account could look good by selling its winners and keeping its losers.
/// `tries`: how many accounts are being compared. The best of ten is easily a lucky one, so the more there are, the more it takes.
pub fn verdict(l: &[Past], random: &[f64], down: f64, tries: usize) -> Verdict {
    let (games, back, spent) = (games(l).len(), l.iter().map(|p| p.tale.back).sum::<f64>() - down.max(0.0), l.iter().map(|p| p.tale.spent).sum::<f64>());
    // One more than we counted: with this many draws nobody can say never.
    let luck = (random.len() - random.partition_point(|x| *x < back - 1e-6) + 1) as f64 / (random.len() + 1) as f64;
    let best = 1.0 - (1.0 - luck).powi(tries.max(1) as i32);
    Verdict { games, luck, word: if games < ENOUGH { Word::Early } else if back <= spent + 0.005 { Word::Behind } else if best < 0.05 { Word::More } else { Word::Luck } }
}
/// In 23 of 100 tries, or in fewer than 1 of 400 when it's rare.
pub fn often(x: f64) -> String { if x >= 0.0095 { format!("in {} of 100 tries", (x * 100.0).round()) } else { format!("in fewer than 1 of {} tries", count(((1.0 / x) / 100.0).floor() * 100.0)) } }

#[cfg(test)]
mod tests {
    use super::*;
    /// 100 shares at 50¢ in a game, that won or lost.
    fn bet(game: usize, won: bool) -> Past { Past { cat: "nba".into(), event: format!("g{game}"), slug: String::new(), title: String::new(), pick: String::new(), at: 0, end: 1, paid: Some(won as u8 as f64), tale: Tale { shares: 100.0, spent: 50.0, back: if won { 100.0 } else { 0.0 }, ..Tale::default() } } }
    fn say(l: &[Past], down: f64, tries: usize) -> Verdict { verdict(l, &random(l), down, tries) }
    #[test]
    fn luck_is_called_luck() {
        let flips = |n: usize, wins: usize| (0..n).map(|i| bet(i, i < wins)).collect::<Vec<_>>();
        // Winning all of 49 still says nothing. Half of 60 is what luck looks like: 55 in 100 get 30 or more.
        assert_eq!(say(&flips(49, 49), 0.0, 1).word, Word::Early);
        let v = say(&flips(60, 30), 0.0, 1);
        assert!(v.word == Word::Behind && (v.luck - 0.55).abs() < 0.03, "{v:?}");
        // 38 of 60: 2.6 in 100 by luck. Alone that's rare, and as the best of ten it isn't.
        let l = flips(60, 38);
        let v = say(&l, 0.0, 1);
        assert!((v.luck - 0.026).abs() < 0.01 && v.word == Word::More && say(&l, 0.0, 10).word == Word::Luck, "{v:?}");
        // Losers that are still open count.
        assert!(say(&l, 600.0, 1).word == Word::Luck && say(&l, 900.0, 1).word == Word::Behind);
        // A gain in an open bet doesn't help.
        assert_eq!(say(&l, -900.0, 1).luck, v.luck);
    }
    #[test]
    fn many_bets_on_one_game_are_one_game() {
        let l: Vec<Past> = (0..200).map(|i| bet(i % 5, true)).collect();
        let v = say(&l, 0.0, 1);
        assert!(v.games == 5 && v.word == Word::Early && (v.luck - 1.0 / 32.0).abs() < 0.01, "{v:?}");
        assert_eq!((often(0.234), often(0.01), often(1.0 / 4001.0)), ("in 23 of 100 tries".into(), "in 1 of 100 tries".into(), "in fewer than 1 of 4,000 tries".into()));
    }
    #[test]
    fn one_side_of_a_game_wins_and_never_both() {
        // Both sides at 40¢ and 45¢: whoever wins, $100 come back.
        let side = |pick: &str, spent: f64| { let mut p = bet(1, true); (p.slug, p.pick, p.tale.spent) = ("m".into(), pick.into(), spent); p };
        assert!(random(&[side("Hornets", 40.0), side("Magic", 45.0)]).iter().all(|x| *x == 100.0));
        // The same side at two prices: between them, only the dearer one wins. At 40¢ nobody wins 60 in 100 times.
        let l = random(&[side("Hornets", 40.0), side("Hornets", 40.0)]);
        assert!(l.iter().all(|x| [0.0, 200.0].contains(x)) && (l.iter().filter(|x| **x == 0.0).count() as f64 / 4000.0 - 0.6).abs() < 0.03);
    }
    #[test]
    fn the_worst_fall_is_kept_when_points_are_not() {
        let (at, mut h) = (|m: i64| Clock { now: m * 60_000, pace: 1.0 }, History::new(0, 10_000.0));
        for (m, x) in [(1, 10_100.0), (2, 9_900.0), (3, 10_050.0)] { h.worth(x, at(m)) }
        assert_eq!((h.fall, h.money.clone()), (200.0, vec![(0, 10_000.0), (180_000, 10_050.0)]));
        for m in 1..20_000 { h.worth(10_000.0, at(m * 10)) }
        assert!(h.fall == 200.0 && h.money.len() <= 401 && h.money[0].0 == 0 && h.money.last().unwrap().0 == 19_999 * 600_000);
        for i in 0..KEEP + 5 { h.end(bet(i, true)) }
        assert!(h.past.len() == KEEP && h.n == KEEP + 5 && h.past[0].event == "g5");
    }
}
