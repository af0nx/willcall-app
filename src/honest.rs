//! Good, or lucky? What the bets in the notebook say about it, and how much is missing before they say anything. No network and no clock, so every case can be tested.
//! It tells what happened. It never says what to bet, what to stop, or that something will work.
use crate::{market::{EPS, cat}, results::{ENOUGH, Past, Verdict, Word, random, verdict}};
use std::collections::{BTreeMap, HashSet};

/// A bet that's over, and what only the person or their list knows about it.
#[derive(Clone, Debug)]
pub struct Bet { pub past: Past, /* days since 1970 */ pub day: Option<i64>, pub sport: String, /* bought during the game */ pub live: Option<bool>, /* what we have for its fee is all of it */ pub fee: bool, /* its row says who played */ pub named: bool }
/// A part of the bets that's big enough to look at alone.
#[derive(Clone, Debug)]
pub struct Part { pub name: String, pub bets: usize, pub made: f64, pub v: Verdict }
#[derive(Clone, Debug)]
pub struct Answer {
    pub bets: usize, pub spent: f64, pub made: f64, /* and in how many bets we know it */ pub fees: f64, pub said: usize, pub v: Verdict,
    /// How often chance does this badly or worse, for whoever is behind.
    pub bad: f64, pub parts: Vec<Part>, /* and what the others need: games */ pub few: Vec<(String, usize)>, /* bets without a day, and bets that don't say who played */ pub undated: usize, pub nameless: usize, /* it looks like more than a bad week */ pub hard: bool, pub days: Option<(i64, i64)>,
}
/// With its fee in it, because that's what the chance has to beat.
fn each(p: &Past) -> f64 { p.tale.spent / p.tale.shares.max(EPS) }
fn games(l: &[&Bet]) -> usize { l.iter().map(|b| b.past.event.as_str()).collect::<HashSet<_>>().len() }
fn made(l: &[&Bet]) -> f64 { l.iter().map(|b| b.past.tale.made()).sum() }
fn judge(l: &[&Bet], tries: usize) -> (Verdict, f64) {
    let past: Vec<Past> = l.iter().map(|b| b.past.clone()).collect();
    let r = random(&past);
    let back: f64 = past.iter().map(|p| p.tale.back).sum();
    (verdict(&past, &r, 0.0, tries), (r.partition_point(|x| *x <= back + 1e-6) + 1) as f64 / (r.len() + 1) as f64)
}
/// By price, by sport, and before or during the game. A bet is in one part of each.
fn split(l: &[Bet]) -> Vec<(String, Vec<&Bet>)> {
    let mut o: Vec<(String, Vec<&Bet>)> = vec![];
    let by = |f: &dyn Fn(f64) -> bool| l.iter().filter(|b| f(each(&b.past))).collect::<Vec<_>>();
    for (name, v) in [("Favorites, over 55¢", by(&|p| p > 0.55 + EPS)), ("Close to even, 45¢ to 55¢", by(&|p| (0.45 - EPS..=0.55 + EPS).contains(&p))), ("Underdogs, under 45¢", by(&|p| p < 0.45 - EPS))] { o.push((name.into(), v)) }
    let mut m = BTreeMap::<String, Vec<&Bet>>::new();
    for b in l.iter().filter(|b| !b.sport.is_empty()) { m.entry(cat(&b.sport).map_or_else(|| b.sport.clone(), |c| c.name.into())).or_default().push(b) }
    let mut m: Vec<_> = m.into_iter().collect();
    m.sort_by_key(|x| std::cmp::Reverse(x.1.len()));
    o.extend(m.into_iter().take(8));
    // Nobody writes down that a bet was made before the game, so without one that was live this says nothing.
    if l.iter().any(|b| b.live == Some(true)) { for (name, live) in [("Before the game", Some(false)), ("During the game", Some(true))] { o.push((name.into(), l.iter().filter(|b| b.live == live).collect())) } }
    o.retain(|x| !x.1.is_empty());
    o
}
/// Bets that grow after losses, or a lot gone in a week. It takes a clear case, because being asked for no reason is no kindness either.
/// Decided on December 26, 2026: at least ten losses, half of them followed by a bet half as big again or more, and twice as often as after a win.
/// Or, in seven days, a thousand dollars and twenty of their usual bets.
fn hard(l: &[Bet]) -> bool {
    let mut l: Vec<&Bet> = l.iter().collect();
    l.sort_by_key(|b| b.day.unwrap_or(0));
    let (mut after, mut up) = ([0, 0], [0, 0]);
    for w in l.windows(2) { let lost = w[0].past.tale.made() < 0.0; after[lost as usize] += 1; up[lost as usize] += (w[1].past.tale.spent >= w[0].past.tale.spent * 1.5) as usize }
    if after[1] >= 10 && up[1] * 2 >= after[1] && up[1] * after[0].max(1) >= 2 * up[0] * after[1] { return true }
    let mut size: Vec<f64> = l.iter().map(|b| b.past.tale.spent).collect();
    size.sort_by(f64::total_cmp);
    let most = (20.0 * size.get(size.len() / 2).copied().unwrap_or(0.0)).max(1000.0);
    let (mut from, mut sum, dated) = (0, 0.0, l.iter().filter_map(|b| Some((b.day?, b.past.tale.made()))).collect::<Vec<_>>());
    // A win at the start of the week doesn't count for the days after it, so every start is tried.
    for i in 0..dated.len() { sum += dated[i].1; while dated[from].0 <= dated[i].0 - 7 || from < i && dated[from].1 > 0.0 { sum -= dated[from].1; from += 1 } if sum <= -most { return true } }
    false
}
pub fn answer(l: &[Bet]) -> Answer {
    let all: Vec<&Bet> = l.iter().collect();
    let (v, bad) = judge(&all, 1);
    let parts = split(l);
    // The best of six is easily a lucky one, so each is held to more.
    let tries = parts.iter().filter(|p| games(&p.1) >= ENOUGH).count();
    let done: Vec<Part> = std::thread::scope(|s| { let t: Vec<_> = parts.iter().filter(|p| games(&p.1) >= ENOUGH).map(|(name, l)| s.spawn(move || Part { name: name.clone(), bets: l.len(), made: made(l), v: judge(l, tries).0 })).collect(); t.into_iter().filter_map(|t| t.join().ok()).collect() });
    let days = l.iter().filter_map(|b| b.day);
    Answer {
        bets: l.len(), spent: l.iter().map(|b| b.past.tale.spent).sum(), made: made(&all), fees: l.iter().filter(|b| b.fee).map(|b| b.past.tale.fee).sum(), said: l.iter().filter(|b| b.fee).count(), v, bad,
        few: parts.iter().map(|p| (p.0.clone(), games(&p.1))).filter(|p| p.1 < ENOUGH).map(|(n, g)| (n, ENOUGH - g)).collect(), parts: done, undated: l.iter().filter(|b| b.day.is_none()).count(), nameless: l.iter().filter(|b| !b.named).count(), hard: hard(l), days: days.clone().min().zip(days.max()),
    }
}
impl Answer {
    pub fn early(&self) -> bool { self.v.word == Word::Early }
    /// Coins out of a hundred that did as well. Never none and never all, because nobody can say that.
    pub fn coins(&self) -> usize { ((self.v.luck * 100.0).round() as usize).clamp(1, 99) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::results::{Dice, Tale};
    /// A bet of $50 a game: what a share costs with its fee, the fee, and if it won.
    fn bet(i: usize, price: f64, fee: f64, won: bool) -> Bet {
        let n = 50.0 / price;
        Bet { past: Past { cat: String::new(), event: format!("g{i}"), slug: String::new(), title: String::new(), pick: String::new(), at: 0, end: 1, paid: Some(won as u8 as f64), tale: Tale { shares: n, spent: 50.0 + fee * n, fee: fee * n, back: if won { n } else { 0.0 }, ..Tale::default() } }, day: Some(20_000 + i as i64), sport: "nba".into(), live: None, fee: fee > 0.0, named: true }
    }
    /// So many bets at a price, of which so many win, spread out evenly.
    fn story(n: usize, price: f64, fee: f64, wins: usize) -> Vec<Bet> { (0..n).map(|i| bet(i, price, fee, (i + 1) * wins / n > i * wins / n)).collect() }
    #[test]
    fn five_people_and_what_happened_to_them() {
        // Lucky: 57 of 100 at 52.4¢, which one coin in five beats or matches.
        let a = answer(&story(100, 0.5238, 0.0, 57));
        assert!(a.v.word == Word::Luck && a.made > 400.0 && (0.10..0.30).contains(&a.v.luck) && !a.hard, "{a:?}");
        // Unlucky: 45 of 100. Behind, and a coin does this badly often enough.
        let a = answer(&story(100, 0.5238, 0.0, 45));
        assert!(a.v.word == Word::Behind && (0.03..0.15).contains(&a.bad) && a.v.luck > 0.9 && a.made < 0.0, "{a:?}");
        // Too much in fees: 41 of 100 at 40¢ is a little ahead, and 1.7¢ a share puts them behind.
        let a = answer(&story(100, 0.40, 0.0168, 41));
        assert!(a.v.word == Word::Behind && a.made < 0.0 && a.made + a.fees > 0.0 && a.said == 100, "{a:?}");
        // Good, or as close as numbers get: 330 of 550 at 52.4¢.
        let a = answer(&story(550, 0.5238, 0.0, 330));
        assert!(a.v.word == Word::More && a.v.luck < 0.01 && a.coins() == 1, "{a:?}");
        // Too few: 20 of 20 says nothing yet, and nothing else is said.
        let a = answer(&story(20, 0.5238, 0.0, 20));
        assert!(a.early() && a.parts.is_empty() && a.few == [("Close to even, 45¢ to 55¢".to_string(), 30), ("NBA".to_string(), 30)], "{a:?}");
    }
    #[test]
    fn people_who_only_flip_coins_are_rarely_called_good() {
        // 300 of them, with 80 fair bets each. Five in a hundred may get the word, and the parts are held to more, so they don't add to it much.
        let mut dice = Dice::new(5);
        let (mut whole, mut part) = (0, 0);
        for _ in 0..300 { let l: Vec<Bet> = (0..160).map(|i| { let p = if i % 2 == 0 { 0.35 } else { 0.62 }; bet(i, p, 0.0, dice.roll() < p) }).collect(); let a = answer(&l); whole += (a.v.word == Word::More) as usize; part += a.parts.iter().any(|p| p.v.word == Word::More) as usize }
        assert!(whole <= 27 && part <= 27, "{whole} {part}");
    }
    #[test]
    fn parts_wait_until_they_have_enough() {
        let mut l = story(60, 0.62, 0.0, 40);
        l.extend(story(70, 0.35, 0.0, 20).into_iter().map(|mut b| { b.past.event = format!("d{}", b.past.event); b.sport = "UFC".into(); b.live = Some(true); b }));
        let a = answer(&l);
        assert_eq!(a.parts.iter().map(|p| (p.name.as_str(), p.bets)).collect::<Vec<_>>(), [("Favorites, over 55¢", 60), ("Underdogs, under 45¢", 70), ("UFC", 70), ("NBA", 60), ("During the game", 70)]);
        assert!(a.few.is_empty() && a.nameless == 0 && a.days == Some((20_000, 20_069)));
        // Ten bets on one game are one game here too.
        let l: Vec<Bet> = story(200, 0.62, 0.0, 130).into_iter().enumerate().map(|(i, mut b)| { b.past.event = format!("g{}", i / 10); b }).collect();
        let a = answer(&l);
        assert!(a.early() && a.v.games == 20 && a.few[0] == ("Favorites, over 55¢".into(), 30));
        assert!(answer(&[]).early());
    }
    #[test]
    fn the_soft_line_takes_a_clear_case() {
        let size = |l: &mut Vec<Bet>, i: usize, x: f64| { let t = &mut l[i].past.tale; let k = x / t.spent; (t.spent, t.shares, t.back) = (x, t.shares * k, t.back * k) };
        // The same bet every time, winning or losing, and sizes that go up and down for no reason.
        let mut l = story(100, 0.5238, 0.0, 40);
        assert!(!hard(&l));
        let mut dice = Dice::new(9);
        for i in 0..100 { size(&mut l, i, 20.0 + 60.0 * dice.roll()) }
        assert!(!hard(&l));
        // Twice as much after every loss, and back to the start after a win.
        let mut l = story(60, 0.5238, 0.0, 25);
        let mut x = 10.0;
        for i in 0..60 { size(&mut l, i, x); x = if l[i].past.tale.made() < 0.0 { (x * 2.0).min(160.0) } else { 10.0 } }
        assert!(hard(&l));
        // $1,250 gone in five days, in bets of $50. Over a month, it's a bad month.
        let mut l = story(25, 0.5238, 0.0, 0);
        for (i, b) in l.iter_mut().enumerate() { b.day = Some(20_000 + i as i64 / 5) }
        assert!(hard(&l));
        for (i, b) in l.iter_mut().enumerate() { b.day = Some(20_000 + i as i64 * 2) }
        assert!(!hard(&l));
    }
}
