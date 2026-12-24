//! The lab: `willcall try-maker http://localhost:9000` plays a maker through made-up games in seconds and says if it's any good.
//! The games come from a seed and nothing else, so there's no real price in here. docs/MAKERS.md says how they're made and what they can't tell.
//! The order goes through the same code as in the practice account: the same rules for when it moves and for who gets filled.
use crate::{exchange::*, makers::{self, Choice, Says}, market::{Book, EPS, View}, office, orders::*, polymarket, practice::{START, Till}};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/* ---------- luck that repeats ---------- */
/// Only sums and products, so a seed gives the same games on every computer.
struct Dice(u64);
impl Dice {
    fn new(seed: u64, game: u64) -> Dice { let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ game.wrapping_mul(0xD1B5_4A32_D192_ED03)); d.roll(); d }
    /// From 0 to 1.
    fn roll(&mut self) -> f64 { self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 }
    fn chance(&mut self, p: f64) -> bool { self.roll() < p }
    /// Around 0, usually within 1.
    fn bell(&mut self) -> f64 { (0..12).map(|_| self.roll()).sum::<f64>() - 6.0 }
    /// From a to b, where doubling is as likely at the bottom as at the top.
    fn between(&mut self, a: f64, b: f64) -> f64 { let (mut lo, mut hi, mut u) = (a, b, self.roll()); for _ in 0..20 { let mid = (lo * hi).sqrt(); if u < 0.5 { hi = mid; u *= 2.0 } else { lo = mid; u = u * 2.0 - 1.0 } } lo }
    fn pick<T: Copy>(&mut self, l: &[T]) -> T { l[((self.roll() * l.len() as f64) as usize).min(l.len() - 1)] }
}

/* ---------- a made-up game ---------- */
const TEAMS: [&str; 12] = ["Otters", "Comets", "Lanterns", "Badgers", "Pilots", "Anchors", "Foxes", "Glaciers", "Mules", "Sparks", "Herons", "Drifters"];
/// A new copy of the line comes this often, in seconds, like the real one.
const COPY: usize = 30;
/// The first game's day. Each one is a day after the one before, so time only goes forward.
const DAY: i64 = 1_798_045_200_000;
/// Everything that happens to one market while an order could wait there. Nobody in it reacts to our order, just like in practice.
struct Game { n: u64, to: Target, usd: f64, /* over the price for sale, in cents */ extra: f64, /* when our order comes, in milliseconds */ at: i64, secs: usize, /* seconds since the last copy, when it comes */ old: usize, /* the line every second, from one copy before our order until the start */ live: Vec<Book> }
/// Buyers and sellers at each cent.
struct Crowd { bids: [f64; 100], asks: [f64; 100], last: usize, size: f64, traded: f64 }
impl Crowd {
    fn bid(&self) -> usize { (1..100).rev().find(|p| self.bids[*p] > 0.0).unwrap_or(0) }
    fn ask(&self) -> usize { (1..100).find(|p| self.asks[*p] > 0.0).unwrap_or(100) }
    /// Someone sells (or buys) this many right away, but not at a price that's silly next to what a share is worth.
    fn take(&mut self, sells: bool, mut n: f64, worth: f64) {
        while n >= 1.0 {
            let p = if sells { self.bid() } else { self.ask() };
            if p == 0 || p == 100 || if sells { (p as f64) < worth - 1.5 } else { p as f64 > worth + 1.5 } { return }
            let there = if sells { &mut self.bids[p] } else { &mut self.asks[p] };
            let k = n.min(*there);
            *there -= k;
            n -= k;
            (self.last, self.size, self.traded) = (p, k, self.traded + k);
        }
    }
    fn book(&self, at: i64) -> Book {
        let l = |ps: &mut dyn Iterator<Item = usize>, q: &[f64; 100]| ps.filter(|p| q[*p] > 0.0).map(|p| (p as f64 / 100.0, q[p])).take(12).collect();
        let mut b = Book::default();
        (b.bids, b.asks, b.last, b.size, b.traded, b.open, b.at) = (l(&mut (1..100).rev(), &self.bids), l(&mut (1..100), &self.asks), Some(self.last as f64 / 100.0), self.size, self.traded, true, at);
        b
    }
}
impl Game {
    fn new(seed: u64, n: u64) -> Game {
        let mut d = Dice::new(seed, n);
        // What a share is really worth, in cents. Nobody sees it, and it's as likely to go up as down.
        let mut worth = 15.0 + d.roll() * 70.0;
        // Shares traded a minute, how many minutes of that wait at each price, how much the worth moves in a minute, and how far buyers and sellers stay from it.
        let (busy, line, wild, gap) = (d.between(20.0, 4000.0), d.between(10.0, 200.0), d.between(0.05, 0.4), d.pick(&[0.1, 0.1, 0.1, 0.6, 1.2, 2.2]));
        let (deep, often) = ((busy * line).max(300.0), (busy / 80.0).clamp(0.5, 40.0) / 120.0);
        // Some prices are more popular than others.
        let liked: Vec<f64> = (0..100).map(|p| (0.5 + d.roll()) * if p % 5 == 0 { 1.5 } else { 1.0 }).collect();
        let (secs, old, usd, extra) = (900 + (d.roll() * 2700.0) as usize, (d.roll() * COPY as f64) as usize, d.pick(&[25.0, 50.0, 100.0, 250.0]), d.pick(&[0.0, 0.0, 0.0, 1.0, 2.0]));
        let (a, b) = ((d.roll() * 12.0) as usize % 12, 1 + (d.roll() * 11.0) as usize % 11);
        let (us, them, at) = (TEAMS[a], TEAMS[(a + b) % 12], DAY + n as i64 * 86_400_000);
        let mut c = Crowd { bids: [0.0; 100], asks: [0.0; 100], last: worth as usize, size: 1.0, traded: (busy * 60.0 * (1.0 + 9.0 * d.roll())).round() };
        let (before, mut live) = (900, Vec::with_capacity(secs + COPY + 1));
        for s in 0..=before + secs {
            let was = worth;
            worth += wild * d.bell() / 7.75;
            // News, in about one game of four: a star is out, or plays after all.
            if d.chance(0.25 / 2400.0) { worth += (2.0 + 6.0 * d.roll()) * if d.chance(0.5) { 1.0 } else { -1.0 } }
            if !(4.0..=96.0).contains(&worth) { worth = was }
            // People come to prices that make sense and leave the ones that don't, a little late.
            for buys in [true, false] {
                let end = if buys { c.ask() } else { c.bid() };
                for (p, liked) in liked.iter().enumerate().skip(1) {
                    let far = if buys { worth - gap / 2.0 - p as f64 } else { p as f64 - worth - gap / 2.0 };
                    let open = if buys { p < end } else { p > end };
                    let q = if buys { &mut c.bids[p] } else { &mut c.asks[p] };
                    if !(-20.0..=14.0).contains(&far) { *q = 0.0; continue }
                    let want = if far >= 0.0 && open { deep * liked * (1.0 + 0.2 * far.min(5.0)) } else { 0.0 };
                    if *q <= 0.0 && want <= 0.0 { continue }
                    // The first copy we see comes long after the market opened.
                    let speed = if s == 0 { 0.5 } else if want > 0.0 { 1.0 / 90.0 } else { (1.0 - far.min(0.0)) / 40.0 };
                    *q = (*q + (want - *q) * (speed * 2.0 * d.roll()).min(1.0)).round();
                    if *q < 1.0 { *q = 0.0 }
                }
            }
            // Whoever trades right away knows a bit more than the line does: more sellers come when the price is about to fall. So being bought from is often bad news.
            let high = (c.bid() + c.ask()) as f64 / 2.0 - worth;
            for sells in if d.chance(0.5) { [true, false] } else { [false, true] } {
                if d.chance(often * (1.0 + 1.5 * if sells { high } else { -high }).clamp(0.1, 5.0)) { let n = busy / 120.0 / often * d.between(0.1, 4.0); c.take(sells, n.round().max(1.0), worth) }
            }
            if s + COPY >= before { live.push(c.book(at + (s as i64 - before as i64) * 1000)) }
        }
        let to = Target { cat: "nba".into(), league: "nba".into(), event: format!("lab-{n}"), slug: format!("lab-{n}"), title: format!("{us} at {them}"), pick: us.into(), long: true, start: at + secs as i64 * 1000, rate: FEE, tick: 0.01, game: true };
        Game { n, to, usd, extra, at, secs, old, live }
    }
    fn now(&self, s: usize) -> &Book { &self.live[s + COPY] }
    /// The copy everyone sees at this second. It can be half a minute old.
    fn copy(&self, s: usize) -> &Book { &self.live[s + COPY - (s + self.old) % COPY] }
    /// The copy, without the prices that are gone by now: what the practice account checks before it sends.
    fn fresh(&self, s: usize) -> Book { let b = self.now(s); self.copy(s).trim((b.bids.first().map(|x| x.0), b.asks.first().map(|x| x.0))) }
    /// What this many shares cost at this second, fee included.
    fn cost(&self, s: usize, shares: f64) -> f64 {
        if shares < EPS { return 0.0 }
        let x = Send { key: "all".into(), slug: self.to.slug.clone(), long: true, buy: true, shares, price: 0.99, life: Life::Now, human: true };
        let r = Till::new().put(&x, self.to.rate, &self.now(s).view(true), self.clock(s));
        r.usd + r.fee + (shares - r.filled) * 0.99
    }
    fn clock(&self, s: usize) -> Clock { Clock { now: self.at + s as i64 * 1000, pace: 1.0 } }
    fn order(&self) -> Order {
        let v = self.fresh(0).view(true);
        let most = v.sell.first().map_or(0.5, |x| x.0) + self.extra / 100.0;
        let mut o = Order::buy(format!("lab-{}", self.n), self.to.clone(), How::Smart, self.usd, Some(((most * 100.0).round() / 100.0).min(0.99)), 0, &v, self.clock(0)).expect("a made-up game always has sellers");
        o.shares = o.shares.floor().max(1.0);
        o
    }
}

/* ---------- playing ---------- */
/// Who chooses the price.
#[derive(Clone, PartialEq, Debug)]
enum Who { /* a program on this computer: the address they typed, and the one we use */ Yours(String, String), /* the one that comes with the app */ App, /* joins the best buyer and never moves */ Still, /* doesn't wait at all */ Now }
impl Who {
    fn name(&self) -> &'static str { match self { Who::Yours(..) => "your maker", Who::App => "the app’s own maker", Who::Still => "staying still", Who::Now => "buying right away" } }
}
/// An answer nobody can use, with what led to it.
#[derive(Clone, Debug)]
struct Fault { why: String, game: u64, sent: Value, got: String }
/// What we notice about a maker over all its games.
#[derive(Default)]
struct Notes { asked: u32, took: Duration, faults: Vec<Fault>, /* in a row, and right now */ row: u32, /* asked over the most */ over: Vec<Fault>, /* no price for a new order */ mute: u32 }
impl Notes { fn lost(&self) -> bool { self.row >= 5 } }
/// How one game went.
#[derive(Clone, Debug, PartialEq)]
struct Played { n: u64, /* on every $100, against buying right away */ saved: f64, asked: f64, filled: f64, moves: u32, /* a place it gave up would have filled first */ gave: bool, /* what a share cost right away, and what it cost this way */ first: f64, paid: f64, /* seconds in line */ waited: usize }

async fn says(w: &Who, q: &Value, n: u64, notes: &mut Notes) -> Says {
    match w {
        Who::App => makers::ask(&Choice::default(), q).await,
        Who::Still => match q["book"]["bids"][0][0].as_f64() { Some(p) if q["order"]["price"].is_null() => Says::At(p), _ => Says::Stay },
        Who::Now => Says::Leave,
        Who::Yours(_, url) => {
            let t = Instant::now();
            let (s, got) = makers::hear(url, q).await;
            (notes.asked, notes.took) = (notes.asked + 1, notes.took + t.elapsed());
            let fault = |why: &str| Fault { why: why.into(), game: n, sent: q.clone(), got: got.clone() };
            notes.row = if let Says::Nothing(why) = &s { notes.faults.push(fault(why)); notes.row + 1 } else { 0 };
            if let (Says::At(p), Some(most)) = (&s, q["order"]["max"].as_f64()) && *p > most + EPS { notes.over.push(fault("")) }
            s
        }
    }
}
/// One order in one game, from the moment it's wanted until the start. It does what the office does with a practice order, without waiting for the clock.
/// `tale`: write down what happens, for someone who wants to read it.
async fn play(g: &Game, w: &Who, notes: &mut Notes, mut tale: Option<&mut Vec<String>>) -> Played {
    let (o, c) = (g.order(), g.clock(0));
    let (id, shares, mut till, mut acc) = (o.id.clone(), o.shares, Till::new(), Real::practice(START, c));
    acc.add(o, c).expect("it fits the limits");
    let (mut said, mut left, mut gave): (Option<(Value, Says)>, Vec<Till>, bool) = (None, vec![], false);
    let (mut s, mut best, mut had) = (0, None, 0.0);
    let reads = tale.is_some();
    let mut tell = |s: usize, text: String| if let Some(t) = &mut tale { let k = g.secs - s; t.push(format!("  {:>2}:{:02}  {text}", k / 60, k % 60)) };
    loop {
        let c = g.clock(s);
        // Most seconds there's nothing to do, and nobody reading.
        if !reads && !acc.due(c, false) { if s >= g.secs { break } s += 1; continue }
        let v = g.copy(s).view(true);
        let top = (v.buy.first().copied(), v.sell.first().copied());
        if best != Some((top.0.map(|x| x.0), top.1.map(|x| x.0))) {
            best = Some((top.0.map(|x| x.0), top.1.map(|x| x.0)));
            let side = |x: Option<(f64, f64)>, none: &str| x.map_or(none.into(), |x| format!("{} ({})", cents(x.0), count(x.1)));
            tell(s, format!("buyers {}, sellers {}", side(top.0, "nobody"), side(top.1, "nobody")));
        }
        for _ in 0..50 {
            let Some(t) = acc.next(c, false) else { break };
            match t {
                Todo::Whole => { let p = fair(g.copy(s)).map(|p| (g.to.slug.clone(), p, false)); acc.saw(till.whole(), p.as_slice(), c) }
                Todo::Plan(_) => {
                    let (o, v) = (&acc.orders[0], office::others(true, v.clone(), &acc.orders[0]));
                    let q = makers::question(o, &v, c.now);
                    // The app asks every 5 seconds. Until there's a new copy or the order changes, nothing it asks is new, so here the last answer stands.
                    let key = json!([v.at, q["order"]["price"], q["order"]["left"]]);
                    let a = match &said { Some((k, a)) if *k == key => a.clone(), _ => { let a = says(w, &q, g.n, notes).await; said = Some((key, a.clone())); a } };
                    let (first, most, mut advice, mut trouble) = (o.part.is_none(), o.price, None, None);
                    match a {
                        Says::At(p) => advice = Some(p),
                        Says::Stay => if first { notes.mute += 1 },
                        Says::Leave => { tell(s, "the maker takes it out of the line".into()); acc.leave(&id, "", c); continue }
                        Says::Nothing(why) => { tell(s, format!("no answer we can use: {why}")); trouble = Some(why) }
                    }
                    acc.trouble(&id, trouble, c);
                    acc.planned(&id, Some(&v), advice, c);
                    if notes.lost() { acc.leave(&id, "", c); }
                    if let Some(p) = advice && p > most + EPS { tell(s, format!("the maker says {}, over the most, which is {}", cents(p), cents(most))) }
                }
                Todo::Place(_, x) => {
                    let Some(x) = polymarket::fit(&x, g.to.tick, 1.0).map(|x| x.0).and_then(|x| acc.sending(&id, x, c)) else { acc.leave(&id, "", c); continue };
                    let r = till.put(&x, g.to.rate, &g.fresh(s).view(true), c);
                    let ahead = View::sum(&v.buy, |p| p >= x.price - EPS);
                    tell(s, if let Where::Refused(_) = r.state { format!("{} is refused: someone already sells there", cents(x.price)) } else { format!("waits at {}, with {} shares at that price or better", cents(x.price), count(ahead)) });
                    acc.answered(&id, Ok(r), c);
                }
                Todo::Look(_, there, _) => {
                    let late = c.now >= g.to.start;
                    let r = till.look(&there, &if late { View::default() } else { v.clone() }, c).ok_or(Oops::No(String::new()));
                    if !late && !gave && acc.orders[0].quit.is_none() && !matches!(&r, Ok(x) if x.state == Where::Filled) { gave = left.iter_mut().any(|t| t.look_all(&v, c)) }
                    acc.looked(&id, r, c);
                    let got = acc.orders[0].got;
                    if got.shares > had + EPS { tell(s, format!("bought {} in line, {} of {} so far", count(got.shares - had), count(got.shares), count(shares))); had = got.shares }
                }
                Todo::Cancel(_, there, _) => { left.push(till.alone(&there)); till.cancel(&there); acc.canceled(&id, Ok(()), c) }
                // A practice order always gets its answer, and its trades are never canceled.
                Todo::Find(..) | Todo::Trace(..) => unreachable!("nothing gets lost in the lab"),
            }
        }
        if acc.orders[0].end.is_some() || s >= g.secs { break }
        s += 1;
    }
    let (o, base) = (&acc.orders[0], g.cost(0, shares));
    let rest = shares - o.got.shares;
    let more = g.cost(s, rest);
    if rest > EPS { tell(s, format!("buys the {} it didn’t get, for {} with the fee", count(rest), money(more))) }
    let paid = o.got.usd + more;
    Played { n: g.n, saved: (base - paid) / base * 100.0, asked: shares, filled: o.got.shares, moves: o.moves, gave, first: base / shares, paid: paid / shares, waited: s }
}

/* ---------- better, or lucky? ---------- */
/// The average, and how far from it the truth can easily be: 19 times in 20 it's no further than this.
fn average(l: &[f64]) -> (f64, f64) {
    let n = l.len().max(1) as f64;
    let m = l.iter().sum::<f64>() / n;
    let v = l.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (n - 1.0).max(1.0);
    (m, 1.96 * (v / n).sqrt())
}
/// `a` against `b` on the same games, one by one.
fn verdict(a: &str, b: &str, l: &[f64]) -> String {
    let ((m, r), n, a) = (average(l), l.len(), format!("{}{}", a[..1].to_uppercase(), &a[1..]));
    if l.iter().all(|x| x.abs() < 1e-9) { return format!("{a} did exactly the same as {b} in all {n} games.") }
    if n < 30 { return format!("{n} games are too few to compare {} with {b}. Play at least 100.", a.to_lowercase()) }
    let range = format!("from {} to {}", money(m - r), money(m + r));
    if m.abs() > r { return format!("{a} is {} than {b} here, and it isn’t just luck: {} {} on every $100, over the same {n} games. The real difference is probably {range}.", if m > 0.0 { "better" } else { "worse" }, money(m.abs()), if m > 0.0 { "more saved" } else { "less saved" }) }
    // With this many games, a difference like this one would show 4 times in 5.
    let need = ((2.8 / 1.96 * r / m).powi(2) * n as f64 / 100.0).ceil() * 100.0;
    format!("{a} or {b}? Can’t tell. The difference is {} on every $100 over the same {n} games, and luck alone does that: it could be anything {range}.{}", money(m), if need <= 20_000.0 { format!(" If it’s real, about {} games would show it.", count(need)) } else { " It’s too small to matter.".into() })
}

/* ---------- saying it ---------- */
const USE: &str = "willcall try-maker http://localhost:9000             your maker, on 300 made-up games\nwillcall try-maker app                               the maker that comes with Willcall\nwillcall try-maker still                             joins the best buyer and never moves\nwillcall try-maker now                               buys right away\n\n  --games 1000    play more games, up to 20,000\n  --seed 2        play other games. The same seed always gives the same ones\n  --game 57       show game 57 step by step";
/// What a good answer looks like, and what's probably wrong with this one.
fn advice(f: &Fault) -> String {
    let v: Value = serde_json::from_str(&f.got).unwrap_or(Value::Null);
    let p = &v["price"];
    if f.why.starts_with("nothing answers") { return "Is it running? Start it in another terminal and leave it there: python3 examples/maker.py. If it was, it crashed: look at what it printed.".into() }
    if f.why.starts_with("it took more") { return "It has 2 seconds, and a good one needs a few thousandths. Do slow things before, not while someone waits for the answer.".into() }
    if f.why.starts_with("it answered with status") { return "Expected status 200. A 500 usually means your code crashed on this question: look at what it printed. Lists can be empty, and price is null before the order is in line.".into() }
    if p.as_str().is_some() { return "The price has to be a number, without quotes: {\"price\": 0.39}".into() }
    if let Some(x) = p.as_f64().filter(|x| (1.0..100.0).contains(x)) { return format!("Prices are in dollars, so {x}¢ is {}: {{\"price\": {}}}", x / 100.0, x / 100.0) }
    "Expected one of these: {\"price\": 0.39} to wait at 39¢, {} to stay, or {\"leave\": true} to leave the line.".into()
}
fn short(s: &str) -> String { let t: String = s.trim().chars().take(300).collect(); if t.is_empty() { "nothing".into() } else { t } }
fn explain(f: &Fault) -> String { format!("  What’s wrong    {}\n  We sent         {}\n  It answered     {}\n  What to do      {}", f.why, f.sent, short(&f.got), advice(f)) }
/// Everything worth saying about a run. The time it took isn't in here, so two runs with one seed say the same.
fn report(w: &Who, seed: u64, all: &[(Who, Vec<Played>)], notes: &Notes) -> String {
    let (l, n) = (&all[0].1, all[0].1.len());
    let (asked, filled) = (l.iter().map(|p| p.asked).sum::<f64>(), l.iter().map(|p| p.filled / p.asked).sum::<f64>() / n as f64);
    let how = |f: &dyn Fn(&Played) -> bool| l.iter().filter(|p| f(p)).count();
    let mut t = format!("{n} made-up games, seed {seed}. {} shares wanted, and whatever didn’t come in line was bought at the start, with the fee.\n\n", count(asked));
    t += &format!("  {:<22}{:>22}{:>14}{:>16}\n", "", "saved on every $100", "came in line", "moves a game");
    for (w, l) in all {
        let (m, r) = average(&l.iter().map(|p| p.saved).collect::<Vec<_>>());
        let k = l.len() as f64;
        t += &format!("  {:<22}{:>22}{:>14}{:>16.1}\n", w.name(), if *w == Who::Now { "$0".into() } else { format!("{} ± {:.2}", signed(m), r) }, format!("{:.0}%", l.iter().map(|p| p.filled / p.asked).sum::<f64>() / k * 100.0), l.iter().map(|p| p.moves as f64).sum::<f64>() / k);
    }
    if *w == Who::Now { return t + "\nBuying right away saves nothing against itself. It’s here to check that the lab adds up.\n" }
    t += &format!("\nFilled: everything in {} games, some in {}, nothing in {}. That’s {:.0}% of the shares.\n", how(&|p| p.filled > p.asked - EPS), how(&|p| p.filled > EPS && p.filled < p.asked - EPS), how(&|p| p.filled < EPS), filled * 100.0);
    let (moved, gave) = (how(&|p| p.moves > 0), how(&|p| p.gave));
    t += &if moved == 0 { "Lost its place: never, because it never moved.\n".to_string() } else { format!("Lost its place: it moved in {moved} games, to the back of the line each time. In {gave} of them, a place it gave up would have filled first.\n") };
    let each = l.iter().map(|p| p.waited as f64).sum::<f64>() / l.iter().map(|p| p.moves as f64 + 1.0).sum::<f64>();
    if each < 120.0 { t += &format!("It moves too often: it stays {each:.0} seconds at a price, on average. A place in line is worth something, so only leave it for a good reason.\n") }
    t += "\nBetter, or lucky?\n";
    let less = |b: &[Played]| l.iter().zip(b).map(|(a, b)| a.saved - b.saved).collect::<Vec<_>>();
    for (b, theirs) in &all[1..] { t += &format!("  {}\n", verdict(w.name(), b.name(), &less(theirs))) }
    t += "  Every version you try gets another chance to be lucky. Before you believe the best one, try it on games it hasn’t seen, with another --seed.\n";
    let mut bad: Vec<&Played> = l.iter().collect();
    bad.sort_by(|a, b| a.saved.total_cmp(&b.saved).then(a.n.cmp(&b.n)));
    t += "\nThe worst games\n";
    for p in bad.iter().take(3) { t += &format!("  game {:<6}{:>8} on every $100. A share cost {} right away and {} this way. {}\n", p.n, signed(p.saved), cents((p.first * 1000.0).round() / 1000.0), cents((p.paid * 1000.0).round() / 1000.0), if p.filled < EPS { "Nothing came in line." } else if p.filled < p.asked - EPS { "Only some came in line." } else { "All of it came in line." }) }
    let name = match w { Who::Yours(u, _) => u.trim_end_matches('/'), Who::App => "app", Who::Still => "still", Who::Now => "now" };
    t += &format!("  See one step by step: willcall try-maker {name} --seed {seed} --game {}\n", bad[0].n);
    if let Some(f) = notes.over.first() { t += &format!("\nIt went over the most {} times. The app never does, so the order waited lower. The first time, in game {}, the most was {} and it answered {}\n", notes.over.len(), f.game, f.sent["order"]["max"], short(&f.got)) }
    if notes.mute > 0 { t += &format!("\nIn {} games its first answer had no price, so nothing was sent, and everything was bought right away. A new order needs a price.\n", notes.mute) }
    if let Some(f) = notes.faults.first() { t += &format!("\n{} answers made no sense, and the order stayed where it was. The first, in game {}:\n{}\n", notes.faults.len(), f.game, explain(f)) }
    t
}
/// +$1.92
fn signed(x: f64) -> String { format!("{}{}", if (x * 100.0).round() > 0.0 { "+" } else { "" }, money(x)) }

/// What they asked for: who, the seed, how many games, and the one to show.
fn read(args: &[String]) -> Result<(Who, u64, Option<u64>, Option<u64>), String> {
    let (mut who, mut set, mut l) = (None, [None; 3], args.iter());
    while let Some(a) = l.next() {
        if let Some(k) = ["--seed", "--games", "--game"].iter().position(|x| x == a) {
            let n = l.next().and_then(|x| x.parse::<u64>().ok()).filter(|n| k == 0 || (1..=20_000).contains(n));
            set[k] = Some(n.ok_or(format!("{a} needs a whole number after it{}.", if k == 0 { "" } else { ", from 1 to 20000" }))?);
        } else if who.is_some() || a.starts_with('-') { return Err(format!("I don’t know what {a} means.\n\n{USE}")) } else {
            who = Some(match a.as_str() { "app" => Who::App, "still" => Who::Still, "now" => Who::Now, url => {
                let u = makers::address(url)?;
                if !reqwest::Url::parse(&u).is_ok_and(|u| makers::here(&u)) { return Err("The lab only talks to makers on this computer. Start yours here, and use an address like http://localhost:9000.".into()) }
                Who::Yours(u.clone(), u)
            } });
        }
    }
    Ok((who.ok_or(USE)?, set[0].unwrap_or(1), set[1], set[2]))
}
/// `willcall try-maker`. Returns what the program ends with: 1 when there's no result.
pub async fn run(args: &[String]) -> i32 {
    let (mut who, seed, games, show) = match read(args) { Ok(x) => x, Err(why) => { eprintln!("{why}"); return 1 } };
    let (t, mut notes, mut l) = (Instant::now(), Notes::default(), vec![]);
    if let Who::Yours(_, u) = &mut who {
        // Looking up the name for every question takes longer than the answer.
        let port = reqwest::Url::parse(u).ok().and_then(|u| u.port_or_known_default()).unwrap_or(80);
        if u.starts_with("http://localhost") && std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1)).is_ok() { *u = u.replacen("localhost", "127.0.0.1", 1) }
    }
    if matches!(who, Who::Yours(..)) {
        says(&who, &makers::example(), 0, &mut notes).await;
        if let Some(f) = notes.faults.first() { eprintln!("Your maker has to answer one question before we start, and it didn’t.\n{}", explain(f)); return 1 }
        notes = Notes::default();
    }
    if let Some(n) = show {
        // One that learns has to live through the games before it, or it wouldn't do the same again.
        if matches!(who, Who::Yours(..)) { for k in 1..n { play(&Game::new(seed, k), &who, &mut notes, None).await; if notes.lost() { break } } }
        let (g, mut tale) = (Game::new(seed, n), vec![]);
        let o = g.order();
        let p = play(&g, &who, &mut notes, Some(&mut tale)).await;
        println!("Game {n}, seed {seed}: {}. Made up, like the teams.\nYou want {} shares of the {}, for {} at most. Right away they cost {} with the fee.\nPrices are what the copy says, up to 30 seconds late. On the left, minutes to the start.\n\n{}\n\nA share cost {} this way and {} right away: {} on every $100.", g.to.title, count(p.asked), g.to.pick, cents(o.price), money(p.first * p.asked), tale.join("\n"), cents((p.paid * 1000.0).round() / 1000.0), cents((p.first * 1000.0).round() / 1000.0), signed(p.saved));
        return 0
    }
    let rivals: Vec<Who> = [Who::App, Who::Still, Who::Now].into_iter().filter(|x| *x != who).collect();
    let mut all: Vec<(Who, Vec<Played>)> = rivals.iter().map(|w| (w.clone(), vec![])).collect();
    // Making games takes longer than playing them, so a few are made ahead, on other cores. Only the maker being tried has to play them one after the other.
    let (most, mut ready) = (games.unwrap_or(300), std::collections::VecDeque::new());
    for n in 1..=most {
        while ready.len() < 8 && n + (ready.len() as u64) <= most {
            let (k, rivals) = (n + ready.len() as u64, rivals.clone());
            ready.push_back(tokio::spawn(async move { let (g, mut l) = (Game::new(seed, k), vec![]); for w in &rivals { l.push(play(&g, w, &mut Notes::default(), None).await) } (g, l) }));
        }
        let (g, theirs) = ready.pop_front().expect("one was just made").await.expect("a made-up game never fails");
        l.push(play(&g, &who, &mut notes, None).await);
        if notes.lost() {
            let f = &notes.faults[notes.faults.len() - 5];
            eprintln!("Your maker gave 5 answers in a row we can’t use, so we stopped in game {}. The app would leave the order where it is and tell you.\n{}", f.game, explain(f));
            return 1
        }
        for ((_, l), p) in all.iter_mut().zip(theirs) { l.push(p) }
        // Nobody waits an hour to find out their maker is slow.
        if games.is_none() && t.elapsed() > Duration::from_secs(60) && n < 300 { println!("Your maker takes {} thousandths of a second to answer, so we stopped after a minute and {n} games. To play them all anyway, add --games 300.\n", (notes.took.as_secs_f64() * 1000.0 / notes.asked.max(1) as f64).round()); break }
    }
    all.insert(0, (who.clone(), l));
    print!("{}", report(&who, seed, &all, &notes));
    eprintln!("\n{}Done in {:.1} seconds.", if notes.asked > 0 { format!("It answered {} questions. ", count(f64::from(notes.asked))) } else { String::new() }, t.elapsed().as_secs_f64());
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn all(w: Who, seed: u64, games: u64) -> Vec<Played> { let mut l = vec![]; for n in 1..=games { l.push(play(&Game::new(seed, n), &w, &mut Notes::default(), None).await) } l }
    fn mean(l: impl Iterator<Item = f64>) -> f64 { average(&l.collect::<Vec<_>>()).0 }

    #[tokio::test]
    async fn buying_right_away_saves_exactly_nothing_against_itself() { assert!(all(Who::Now, 1, 100).await.iter().all(|p| p.saved == 0.0 && p.filled == 0.0 && p.waited == 0 && p.first == p.paid)) }
    #[tokio::test]
    async fn a_seed_always_gives_the_same_games() {
        let (a, b, c) = (all(Who::App, 7, 40).await, all(Who::App, 7, 40).await, all(Who::App, 8, 40).await);
        assert!(a == b && a != c);
        let say = |l: &[Played]| report(&Who::App, 7, &[(Who::App, l.to_vec()), (Who::Still, l.to_vec())], &Notes::default());
        assert_eq!(say(&a), say(&b));
        // On every computer, too. When this changes, the games changed: run examples/table.mjs again.
        let (g, h) = (Game::new(1, 1), Game::new(1, 300));
        assert_eq!((g.secs, g.order().shares, h.secs, h.order().shares), (3174, 384.0, 1642, 64.0));
        assert_eq!((g.now(g.secs).traded, h.now(h.secs).traded), (148_263.0, 524_987.0));
    }
    #[test]
    fn a_line_always_makes_sense() {
        for n in 1..60 {
            let g = Game::new(3, n);
            for (s, b) in g.live.iter().enumerate() {
                assert!(!b.bids.is_empty() && !b.asks.is_empty() && b.bids[0].0 < b.asks[0].0, "game {n}, second {s}");
                assert!(b.bids.windows(2).all(|x| x[0].0 > x[1].0) && b.asks.windows(2).all(|x| x[0].0 < x[1].0) && b.bids.iter().chain(&b.asks).all(|x| x.1 >= 1.0));
                assert!(s == 0 || b.traded >= g.live[s - 1].traded);
            }
            // What everyone sees is up to half a minute old, and never from the future.
            for s in 0..=g.secs { let old = g.clock(s).now - g.copy(s).at; assert!((0..30_000).contains(&old), "game {n}, second {s}: {old}") }
        }
    }
    /// If the price had a direction, the lab would teach people to bet on it instead of teaching them to wait.
    #[test]
    fn waiting_until_the_start_to_buy_is_no_better_than_buying_now() {
        let l: Vec<f64> = (1..=1500).map(|n| { let g = Game::new(5, n); let now = g.cost(0, 50.0); (now - g.cost(g.secs, 50.0)) / now * 100.0 }).collect();
        let (m, r) = average(&l);
        assert!(m.abs() < r, "{m} ± {r}");
    }
    #[tokio::test]
    async fn being_bought_from_is_often_bad_news() {
        let mut l = [vec![], vec![]];
        for n in 1..=300 { let g = Game::new(9, n); let p = play(&g, &Who::Still, &mut Notes::default(), None).await; l[(p.filled > p.asked - EPS) as usize].push(g.cost(g.secs, 1.0) - g.cost(0, 1.0)) }
        let [missed, filled] = l.map(|l| (l.len(), mean(l.into_iter())));
        assert!(filled.0 > 60 && missed.0 > 60 && filled.1 < -0.003 && missed.1 > 0.003, "filled {filled:?}, missed {missed:?}");
    }
    /// The same order in the practice account, looked at every 5 seconds like the app does, gets the same shares for the same money.
    #[tokio::test]
    async fn the_lab_and_the_practice_account_agree_on_who_gets_filled() {
        let (mut some, mut none) = (0, 0);
        for n in 1..=80 {
            let g = Game::new(11, n);
            let p = play(&g, &Who::Still, &mut Notes::default(), None).await;
            let price = g.copy(0).bids[0].0;
            let x = Send { key: "a".into(), slug: g.to.slug.clone(), long: true, buy: true, shares: g.order().shares, price, life: Life::Until(g.to.start), human: true };
            let mut till = Till::new();
            let mut r = till.put(&x, g.to.rate, &g.fresh(0).view(true), g.clock(0));
            if matches!(r.state, Where::Refused(_)) { continue }
            for s in (5..g.secs).step_by(5) { r = till.look(&r.id, &g.copy(s).view(true), g.clock(s)).unwrap() }
            assert_eq!(p.filled, r.filled, "game {n}");
            assert!((r.usd - r.filled * price).abs() < 1e-6);
            if r.filled > 0.0 { some += 1 } else { none += 1 }
        }
        assert!(some > 15 && none > 15, "{some} and {none}");
    }
    #[test]
    fn better_worse_or_lucky() {
        let l = |m: f64, n: usize| (0..n).map(|i| m + if i % 2 == 0 { 3.0 } else { -3.0 }).collect::<Vec<_>>();
        assert!(verdict("your maker", "staying still", &l(1.0, 300)).starts_with("Your maker is better than staying still here, and it isn’t just luck: $1 more saved"));
        assert!(verdict("your maker", "staying still", &l(-1.0, 300)).contains("worse than") );
        let t = verdict("your maker", "staying still", &l(0.1, 300));
        assert!(t.contains("Can’t tell") && t.contains("it could be anything from −$0.24 to $0.44") && t.contains("about 7,100 games"), "{t}");
        assert!(verdict("your maker", "staying still", &l(0.0, 300)).contains("exactly the same") || !l(0.0, 300).iter().all(|x| *x == 0.0));
        assert!(verdict("a", "b", &[0.0; 50]).contains("exactly the same") && verdict("a", "b", &l(5.0, 10)).contains("too few"));
    }
    #[test]
    fn what_people_type() {
        let r = |s: &str| read(&s.split_whitespace().map(String::from).collect::<Vec<_>>());
        assert_eq!(r("http://localhost:9000 --seed 4 --games 50"), Ok((Who::Yours("http://localhost:9000/".into(), "http://localhost:9000/".into()), 4, Some(50), None)));
        assert_eq!(r("--game 9 app"), Ok((Who::App, 1, None, Some(9))));
        assert!(r("").unwrap_err().contains("willcall try-maker") && r("app still").is_err() && r("app --fast").is_err() && r("app --seed").is_err() && r("app --games 0").is_err() && r("app --games 1e9").is_err());
        assert!(r("https://example.com/").unwrap_err().contains(if cfg!(feature = "rehearsal") { "https" } else { "this computer" }));
    }
    #[test]
    fn a_wrong_answer_gets_a_useful_one() {
        let f = |why: &str, got: &str| advice(&Fault { why: why.into(), game: 1, sent: json!({}), got: got.into() });
        assert!(f("its price isn’t", r#"{"price": 39}"#).contains("39¢ is 0.39") && f("its price isn’t", r#"{"price": "0.39"}"#).contains("without quotes") && f("its answer isn’t", "0.39").contains("Expected one of these"));
        assert!(f("it took more than 2 seconds", "").contains("2 seconds") && f("nothing answers at its address", "").contains("another terminal") && f("it answered with status 500", "").contains("crashed"));
    }
    /// The games come from a seed. Nothing in here may look at a real price.
    #[test]
    fn the_lab_has_no_way_out() {
        let code = include_str!("lab.rs").split("#[cfg(test)]").next().unwrap();
        for word in ["Market", "place::", "vault", "House", "Us::", "gateway", ".get(\"", "fs::"] { assert!(!code.contains(word), "lab.rs mentions {word}") }
    }
}
