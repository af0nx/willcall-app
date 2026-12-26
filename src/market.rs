//! Prices from the public Polymarket US feed, read straight from the exchange by this computer. No key goes with these.
//! A single market comes as a copy that's made again every 30 seconds. Lists of games are fresh, so those say what a side costs this second.
use crate::{exchange::LISTED, place, start::Glance, time as tempo};
use serde::Serialize;
use serde_json::Value;
use std::{collections::{BTreeSet, HashMap, VecDeque}, future::Future, sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::{AtomicI64, Ordering::Relaxed}}, time::Duration};
use tokio::time::Instant;

/// Anything under this is rounding, not shares or money.
pub const EPS: f64 = 1e-6;
pub type Res<T> = Result<T, String>;
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(PoisonError::into_inner) }

type Slot<T> = Arc<tokio::sync::Mutex<Option<((Instant, i64), Res<Arc<T>>)>>>;
/// How old an answer is. On some systems the first clock stops while the computer sleeps, and yesterday's price would look like it came just now.
fn since((t, wall): (Instant, i64), now: i64) -> Duration { t.elapsed().max(Duration::from_millis((now - wall).max(0) as u64)) }
pub struct Cache<T>(Arc<Mutex<HashMap<String, Slot<T>>>>);
impl<T> Default for Cache<T> { fn default() -> Self { Cache(Arc::default()) } }
impl<T> Clone for Cache<T> { fn clone(&self) -> Self { Cache(self.0.clone()) } }
impl<T> Cache<T> {
    /// People asking for the same thing at the same time wait for one request.
    pub async fn get<F: Future<Output = Res<T>>>(&self, key: &str, ttl: Duration, f: impl FnOnce() -> F) -> Res<Arc<T>> { self.keep(key, |x| x.map_or(ttl.min(Duration::from_secs(2)), |_| ttl), f).await }
    /// The last answer and its age, for whoever doesn't wait. None: there's none, or a new one is on its way.
    fn last(&self, key: &str) -> Option<(Res<Arc<T>>, Duration)> { let slot = lock(&self.0).get(key)?.clone(); let s = slot.try_lock().ok()?; s.as_ref().map(|(t, r)| (r.clone(), since(*t, tempo::now()))) }
    /// The same, for answers that know how long they last.
    async fn keep<F: Future<Output = Res<T>>>(&self, key: &str, ttl: impl Fn(Option<&T>) -> Duration, f: impl FnOnce() -> F) -> Res<Arc<T>> {
        let slot = {
            let mut m = lock(&self.0);
            if m.len() > 4000 { m.retain(|_, s| Arc::strong_count(s) > 1 || s.try_lock().is_ok_and(|x| x.as_ref().is_some_and(|x| since(x.0, tempo::now()) < Duration::from_secs(600)))) }
            m.entry(key.into()).or_default().clone()
        };
        let mut s = slot.lock().await;
        if let Some((t, r)) = &*s && since(*t, tempo::now()) < ttl(r.as_deref().ok()) { return r.clone() }
        let r = f().await.map(Arc::new);
        *s = Some(((Instant::now(), tempo::now()), r.clone()));
        r
    }
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Team {
    pub name: String, pub icon: Option<String>, pub home: bool, /* wins and losses so far */ pub record: Option<String>,
    /// CHA, the logo for dark pages, the team's color on light and on dark pages, and its points in a game that started.
    pub tag: Option<String>, pub night: Option<String>, pub color: Option<[String; 2]>, pub points: Option<u32>,
    #[serde(skip)] pub words: Vec<String>, #[serde(skip)] pub team: Option<String>,
}
#[derive(Serialize, Clone, Debug)]
pub struct Line { pub slug: String, pub name: String, pub bid: Option<f64>, pub ask: Option<f64>, #[serde(skip)] pub fee: f64, pub tick: f64, #[serde(skip)] pub desc: String, pub long: Team, pub short: Team }
impl Line {
    pub fn mid(&self) -> Option<f64> { match (self.bid, self.ask) { (Some(b), Some(a)) => Some((a + b) / 2.0), (b, a) => b.or(a) } }
    pub(crate) fn open(&self) -> bool { self.bid.is_some() && self.ask.is_some() && self.mid().is_some_and(|p| p > 0.03 && p < 0.97) }
    pub fn kind(&self) -> LineKind {
        // The exchange starts the name of a spread with asc and of a total with tsc.
        if self.slug.starts_with("asc-") { LineKind::Spread } else if self.slug.starts_with("tsc-") { LineKind::Total } else if self.long.team.is_some() && self.short.team.is_some() && self.long.team != self.short.team { LineKind::Winner } else { LineKind::Other }
    }
    /// Can an order wait in line here? We measured how lines move on who wins, and not on spreads or totals.
    pub fn lines_up(&self) -> bool { !matches!(self.kind(), LineKind::Spread | LineKind::Total) }
    /// 3.5 when the long side gets 3.5 points, −3.5 when it gives them. For a total, the points.
    pub fn points(&self) -> Option<f64> {
        let mut t = self.slug.rsplit('-');
        let n: f64 = t.next()?.replace("pt", ".").parse().ok()?;
        match (self.kind(), t.next()) { (LineKind::Spread, Some("neg")) => Some(-n), (LineKind::Spread, Some("pos")) | (LineKind::Total, _) => Some(n), _ => None }
    }
}
/// Who wins, by how many, how many points both teams score, or any other question.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineKind { Winner, Spread, Total, Other }
/// +3.5 or −3.5
pub fn signed(x: f64) -> String { format!("{}{}", if x < 0.0 { "−" } else { "+" }, x.abs()) }
#[derive(Serialize, Clone, Debug)]
pub struct Event { pub id: String, pub title: String, pub cat: &'static str, pub league: String, pub start: i64, pub end: Option<i64>, pub game: bool, pub score: Option<String>, /* Nothing before the start, then Q3 4:12, HT, and Final */ pub period: Option<String>, pub lines: Vec<Line> }
impl Event {
    /// Something people play. Soccer is a sport and not a `game` here, because it has three results.
    pub fn sport(&self) -> bool { !self.league.is_empty() }
    /// The game ended. Its market can take a few more minutes to pay.
    pub fn over(&self) -> bool { self.period.as_deref().is_some_and(|p| p.starts_with("Final")) }
    /// Bowl games are played on neutral ground, whatever the feed calls home.
    pub fn neutral(&self) -> bool { let t = tempo::et(self.start); self.league == "cfb" && (t.m == 1 || t.m == 12 && t.d >= 21) }
}

pub struct Cat { pub id: &'static str, pub name: &'static str, pub leagues: &'static [&'static str] }
pub const CATS: [Cat; 16] = [
    Cat { id: "nba", name: "NBA", leagues: &["nba"] },
    Cat { id: "nhl", name: "NHL", leagues: &["nhl"] },
    Cat { id: "nfl", name: "NFL", leagues: &["nfl"] },
    Cat { id: "cfb", name: "College football", leagues: &["cfb"] },
    Cat { id: "cbb", name: "College basketball", leagues: &["cbb"] },
    Cat { id: "mlb", name: "MLB", leagues: &["mlb"] },
    Cat { id: "tennis", name: "Tennis", leagues: &["atp", "wta"] },
    Cat { id: "epl", name: "Soccer", leagues: &["epl", "ucl", "lal"] },
    Cat { id: "politics", name: "Politics", leagues: &[] },
    Cat { id: "macro", name: "Economy", leagues: &[] },
    Cat { id: "finance", name: "Companies and stocks", leagues: &[] },
    Cat { id: "crypto", name: "Crypto", leagues: &[] },
    Cat { id: "climate", name: "Weather", leagues: &[] },
    Cat { id: "culture", name: "Culture", leagues: &[] },
    Cat { id: "technology", name: "Technology", leagues: &[] },
    Cat { id: "geopolitics", name: "World", leagues: &[] },
];
pub fn cat(id: &str) -> Option<&'static Cat> { CATS.iter().find(|c| c.id == id) }

/// Numbers come as 0.39, "0.39" or {"value": "0.39"}.
pub fn num(v: &Value) -> Option<f64> {
    match v { Value::Number(n) => n.as_f64(), Value::String(s) => s.parse().ok(), Value::Object(o) => num(o.get("value")?), _ => None }.filter(|x| x.is_finite())
}
/// Words from outside, on one line, so they can't look like lines of ours. Without the letters nobody sees and the ones that turn the text around.
pub fn clean(s: &str) -> String {
    let hidden = |c: &char| matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}');
    s.split(|c: char| c.is_whitespace() || c.is_control()).map(|w| w.chars().filter(|c| !hidden(c)).collect::<String>()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}
pub(crate) fn text(v: &Value) -> Option<String> { v.as_str().map(clean).filter(|s| !s.is_empty()) }
pub(crate) fn round(x: f64) -> f64 { (x * 1e6).round() / 1e6 }
fn yes(v: &Value) -> bool { v.as_bool() == Some(true) }

/// What Americans call the team. College teams go by their school: "Wildcats" could be Kentucky or Arizona.
fn called(league: &str, side: &Value) -> String {
    let t = &side["team"];
    let first = |k: &[&Value]| k.iter().find_map(|v| text(v)).unwrap_or_default();
    match league {
        "cbb" => first(&[&t["safeName"], &t["name"], &side["description"]]),
        _ => first(&[&side["description"], &t["alias"], &t["name"]]),
    }
}
/// Arsenal FC is Arsenal.
fn club(n: &str) -> String { n.split(' ').filter(|w| !["FC", "AFC", "CF"].contains(w)).collect::<Vec<_>>().join(" ") }
/// In the first months of the season the feed still carries last season's college basketball records. No team has played 28 games before mid-February.
fn record(league: &str, r: String, start: i64) -> Option<String> {
    let (n, t) = (r.split('-').filter_map(|x| x.parse::<u32>().ok()).sum::<u32>(), tempo::et(start));
    (n > 0 && !(league == "cbb" && n >= 28 && (t.m >= 10 || t.m == 1 || t.m == 2 && t.d < 15))).then_some(r)
}
fn team(league: &str, s: &Value, start: i64) -> Team {
    let t = &s["team"];
    let url = |k: &str| text(&t[k]).filter(|u| u.starts_with("https://"));
    let hex = |k: &str| text(&t["color"][k]).filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()));
    let name = called(league, s);
    let sport = !league.is_empty();
    let words = [text(&t["alias"]), text(&t["name"]), Some(name.clone()).filter(|_| sport && !t.is_null())].into_iter().flatten().collect();
    // For college basketball the feed has no logos, only sneakers in the team's color. The color says the same without the puzzle.
    let icon = url("logo").or_else(|| url("longIcon")).filter(|_| league != "cbb");
    Team { icon: icon.clone(), night: url("longIconDark").filter(|n| league != "cfb" && icon.is_some() && Some(n) != icon.as_ref()), home: t["ordering"] == "home", record: text(&t["record"]).filter(|_| sport).and_then(|r| record(league, r, start)), tag: text(&t["displayAbbreviation"]).filter(|x| x.len() <= 6), color: hex("light").zip(hex("dark")).map(|(a, b)| [a, b]), points: None, words, team: text(&t["name"]), name }
}
fn line(m: &Value, league: &str, start: i64) -> Option<Line> {
    let none = vec![];
    let sides = m["marketSides"].as_array().unwrap_or(&none);
    let side = |long: bool| sides.iter().find(|s| yes(&s["long"]) == long).map_or_else(Team::default, |s| team(league, s, start));
    let slug = text(&m["slug"]).filter(|s| plain(s))?;
    let mut name = text(&m["titleShort"]).or_else(|| text(&m["title"])).unwrap_or_default();
    // Soccer asks about each result by itself: AST (Reg. Time), yes or no. People say Aston Villa, or a draw.
    if m["marketType"] == "drawable_outcome" { let t = &sides.first().unwrap_or(&Value::Null)["team"]; name = text(&t["safeName"]).or_else(|| text(&t["name"])).map_or("Draw".into(), |n| club(&n)) }
    // Once it's decided, the only price left is the result: 1 for the side that was right.
    let end = if yes(&m["closed"]) { sides.iter().find(|s| yes(&s["long"])).and_then(|s| num(&s["price"])).filter(|p| [0.0, 0.5, 1.0].contains(p)) } else { None };
    Some(Line { slug, name, bid: end.or(num(&m["bestBidQuote"])), ask: end.or(num(&m["bestAskQuote"])), fee: num(&m["feeCoefficient"]).filter(|f| *f > 0.0 && *f < 1.0).unwrap_or(LISTED), tick: num(&m["orderPriceMinTickSize"]).filter(|t| *t >= 0.0001 && *t <= 0.05).unwrap_or(0.01), desc: text(&m["description"]).unwrap_or_default(), long: side(true), short: side(false) })
}
/// Names that can go in an address.
fn plain(s: &str) -> bool { !s.is_empty() && s.len() <= 200 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) }
/// `past`: also read what is already closed.
fn parse_event(e: &Value, c: &'static Cat, league: &str, past: bool) -> Option<Event> {
    if yes(&e["hidden"]) || yes(&e["closed"]) && !past { return None }
    let time = |k: &str| e[k].as_str().and_then(tempo::iso);
    let start = time("startTime").or_else(|| time("startDate"))?;
    let all: Vec<&Value> = e["markets"].as_array()?.iter().filter(|m| !yes(&m["hidden"]) && (past || !yes(&m["closed"]))).collect();
    let mut lines: Vec<Line> = all.iter().filter_map(|m| line(m, league, start)).collect();
    // A game is the market on who wins. A spread also has two teams, so it only counts as the winner when it doesn't say what it is.
    let kind = |l: &Line| all.iter().find(|m| m["slug"] == l.slug.as_str()).and_then(|m| text(&m["marketType"]));
    let i = if c.leagues.is_empty() { None } else { lines.iter().position(|l| l.kind() == LineKind::Winner && kind(l).is_none_or(|k| k == "moneyline")) };
    let mut title = text(&e["title"])?;
    if let Some(i) = i {
        lines = vec![lines.swap_remove(i)];
        let l = &mut lines[0];
        // The score follows the order of the teams.
        if let Some((a, b)) = e["score"].as_str().and_then(|s| s.split_once('-')).and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))) {
            let turned = text(&e["teams"][0]["name"]).is_some_and(|t| Some(t) == l.short.team);
            (l.long.points, l.short.points) = if turned { (Some(b), Some(a)) } else { (Some(a), Some(b)) };
        }
    }
    if lines.is_empty() { return None }
    // Before the start the feed says 0-0 and NS. With `ended` or `live` we don't have to guess from the codes, which change from league to league.
    let code = text(&e["period"]).filter(|p| p != "NS");
    let more = |p: &str| ["OT", "AET", "SO", "AP"].iter().any(|x| p.contains(x));
    let period = if yes(&e["ended"]) { Some(if code.as_deref().is_some_and(more) { "Final, overtime" } else { "Final" }.into()) } else if e["live"].is_boolean() && i.is_some() && !yes(&e["live"]) { None } else {
        // Basketball and football clocks count down. We haven't seen hockey's yet.
        let clock = text(&e["elapsed"]).filter(|t| t.contains(':') && ["nba", "nfl", "cfb", "cbb"].contains(&league));
        code.map(|p| match clock { Some(t) if p != "HT" => format!("{p} {t}"), _ => p }).or_else(|| (i.is_some() && yes(&e["live"])).then(|| "Live".into()))
    };
    if period.is_none() { for l in &mut lines { (l.long.points, l.short.points) = (None, None) } }
    let mut ev = Event { id: text(&e["slug"]).filter(|s| plain(s))?, title: String::new(), cat: c.id, league: league.into(), start, end: time("endDate"), game: i.is_some(), score: text(&e["score"]).filter(|_| i.is_none() || period.is_some()), period, lines };
    if ev.game {
        let l = &ev.lines[0];
        title = match (l.long.home, l.short.home) { (false, true) if !ev.neutral() => format!("{} at {}", l.long.name, l.short.name), (true, false) if !ev.neutral() => format!("{} at {}", l.short.name, l.long.name), _ => format!("{} vs. {}", l.long.name, l.short.name) };
    } else if ev.sport() { title = club(&title) }
    ev.title = title;
    Some(ev)
}
/// Spreads and totals of a game, with names people can read: Magic −3.5, Over 207.5. If what the feed says about a side doesn't add up, the line is left out, because the wrong side costs money.
fn extra(e: &Event, v: &Value) -> Vec<Line> {
    let base = &e.lines[0];
    let goals = if e.league == "nhl" { "goals" } else { "points" };
    let mut out: Vec<Line> = v["events"][0]["markets"].as_array().into_iter().flatten().filter(|m| !yes(&m["closed"]) && !yes(&m["hidden"])).filter_map(|m| {
        let mut l = line(m, &e.league, e.start)?;
        let (n, said) = (l.points()?, |long: bool| m["marketSides"].as_array()?.iter().find(|s| yes(&s["long"]) == long).and_then(|s| text(&s["description"])));
        match l.kind() {
            LineKind::Spread => {
                let (a, b) = (said(true)?.parse::<f64>().ok()?, said(false)?.parse::<f64>().ok()?);
                if (a - n).abs() > 1e-9 || (a + b).abs() > 1e-9 { return None }
                let side = |t: &Team, n: f64| [&base.long, &base.short].into_iter().find(|x| x.team == t.team).map(|x| Team { name: format!("{} {}", x.name, signed(n)), ..x.clone() });
                (l.long, l.short) = (side(&l.long, a)?, side(&l.short, b)?);
                if l.long.team == l.short.team { return None }
                l.name = format!("Spread, {}", if n > 0.0 { &l.short.name } else { &l.long.name });
            }
            LineKind::Total => {
                if (said(true)?.as_str(), said(false)?.as_str()) != ("Over", "Under") { return None }
                l.name = format!("Total {goals}, {n}");
                (l.long, l.short) = (Team { name: format!("Over {n}"), ..Default::default() }, Team { name: format!("Under {n}"), ..Default::default() });
            }
            _ => return None,
        }
        Some(l)
    }).collect();
    out.sort_by(|a, b| (a.kind() == LineKind::Total).cmp(&(b.kind() == LineKind::Total)).then(a.points().unwrap_or(0.0).total_cmp(&b.points().unwrap_or(0.0))));
    out
}

/// The best prices of every market in a list.
fn best(v: &Value) -> HashMap<String, Best> {
    let p = |v: &Value| num(v).filter(|p| *p > EPS && *p < 1.0 - EPS);
    v["events"].as_array().into_iter().flatten().filter_map(|e| e["markets"].as_array()).flatten().filter_map(|m| Some((m["slug"].as_str()?.to_string(), (p(&m["bestBidQuote"]), p(&m["bestAskQuote"]))))).collect()
}

/// When every game in a list starts, and if it's being played or over.
fn starts(v: &Value) -> impl Iterator<Item = (String, (i64, bool))> { v["events"].as_array().into_iter().flatten().filter_map(|e| Some((text(&e["slug"])?, (e["startTime"].as_str().and_then(tempo::iso)?, yes(&e["live"]) || yes(&e["ended"]))))) }

/// How many events the exchange sends at a time.
const PAGE: usize = 50;
/// In order of their start. Two games between the same teams on the same day say which one they are.
fn tidy(l: &mut [Event]) {
    l.sort_by_key(|e| e.start);
    let key = |e: &Event| (e.title.clone(), tempo::et(e.start).n);
    for i in 0..l.len() {
        let k = key(&l[i]);
        let same: Vec<usize> = (i..l.len()).filter(|j| l[*j].game && key(&l[*j]) == k).collect();
        if same.len() > 1 { for (n, j) in same.into_iter().enumerate() { l[j].title = format!("{}, game {}", k.0, n + 1) } }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    pub bids: Vec<(f64, f64)>, pub asks: Vec<(f64, f64)>, pub last: Option<f64>, /* shares in that last trade */ pub size: f64, /* shares ever traded there */ pub traded: f64, pub open: bool,
    /* when the exchange made this copy, and how long it keeps handing out the same one */ pub at: i64, same: Duration,
}
/// The same book seen from the side being bought.
#[derive(Clone, Debug, Default)]
pub struct View { pub buy: Vec<(f64, f64)>, pub sell: Vec<(f64, f64)>, pub last: Option<f64>, pub size: f64, pub traded: f64, pub open: bool, pub at: i64 }
impl View {
    /// Shares in one of the lists whose price passes.
    pub fn sum(l: &[(f64, f64)], f: impl Fn(f64) -> bool) -> f64 { l.iter().filter(|x| f(x.0)).map(|x| x.1).sum() }
    /// The line without this order of ours, which the exchange counts like anyone else's.
    pub fn without(mut self, price: f64, shares: f64) -> View {
        for x in &mut self.buy { if (x.0 - price).abs() < EPS { x.1 -= shares } }
        self.buy.retain(|x| x.1 > EPS);
        self
    }
}
impl Book {
    pub fn parse(v: &Value) -> Res<Book> {
        let d = &v["marketData"];
        if !d.is_object() { return Err("no order book".into()) }
        let l = |k: &str| -> Vec<(f64, f64)> { d[k].as_array().map(|a| a.iter().filter_map(|x| Some((num(&x["px"])?, num(&x["qty"])?))).filter(|x| x.0 > 0.0 && x.0 < 1.0 && x.1 > 0.0).collect()).unwrap_or_default() };
        let (mut bids, mut asks, s) = (l("bids"), l("offers"), &d["stats"]);
        bids.sort_by(|a, b| b.0.total_cmp(&a.0));
        asks.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(Book { bids, asks, last: num(&s["lastTradePx"]).filter(|p| *p > 0.0), size: num(&s["lastTradeQty"]).unwrap_or(0.0), traded: num(&s["sharesTraded"]).unwrap_or(0.0), open: d["state"] == "MARKET_STATE_OPEN", at: 0, same: Duration::ZERO })
    }
    /// Without what's gone by now: nobody sells under the best price there is, and nobody pays more than the best offer.
    pub fn trim(&self, (bid, ask): Best) -> Book {
        let mut b = self.clone();
        b.asks.retain(|x| ask.is_some_and(|p| x.0 >= p - EPS));
        b.bids.retain(|x| bid.is_some_and(|p| x.0 <= p + EPS));
        b
    }
    pub fn mid(&self) -> Option<f64> { Some((self.bids.first()?.0 + self.asks.first()?.0) / 2.0) }
    pub fn view(&self, long: bool) -> View {
        let flip = |l: &[(f64, f64)]| l.iter().map(|x| (round(1.0 - x.0), x.1)).collect();
        let (buy, sell) = if long { (self.bids.clone(), self.asks.clone()) } else { (flip(&self.asks), flip(&self.bids)) };
        View { buy, sell, last: self.last.map(|p| if long { p } else { round(1.0 - p) }), size: self.size, traded: self.traded, open: self.open, at: self.at }
    }
}

/// The highest offer to buy and the lowest price for sale, right now.
pub type Best = (Option<f64>, Option<f64>);
/// Halfway between the two, when they're close. Between 5¢ and 99¢ there's no price, and taking one could look like a day's loss and stop someone's betting.
fn middle((bid, ask): Best) -> Option<f64> { let (b, a) = (bid?, ask?); (a - b < 0.1 + EPS).then_some((a + b) / 2.0) }
/// Requests of one kind: when the latest ones went, and until when nobody asks because the exchange said so.
/// Everyone on this computer waits in the same one. Whoever is about to bet goes before those who only watch.
struct Lane { most: usize, every: f64, went: VecDeque<Instant>, shut: Option<Instant>, /* who waits, oldest first */ line: VecDeque<(u64, String)>, n: u64, /* what someone needs right now, and how many of them */ eager: HashMap<String, u32> }
impl Lane {
    fn new(most: usize, every: f64) -> Mutex<Lane> { Mutex::new(Lane { most, every, went: VecDeque::new(), shut: None, line: VecDeque::new(), n: 0, eager: HashMap::new() }) }
    /// When there's room for one more.
    fn free(&self, now: Instant, pace: f64) -> Instant { self.shut.unwrap_or(now).max(if self.went.len() < self.most { now } else { self.went[self.went.len() - self.most] + Duration::from_secs_f64(self.every * pace) }).max(now) }
    fn join(&mut self, path: &str) -> u64 { self.n += 1; self.line.push_back((self.n, path.into())); self.n }
    /// May this one go now? If not, when to ask again.
    fn turn(&mut self, id: u64, now: Instant, pace: f64) -> Option<Instant> {
        let at = self.free(now, pace);
        if at > now { return Some(at) }
        let first = self.line.iter().find(|x| self.eager.contains_key(&x.1)).or(self.line.front()).map(|x| x.0);
        if first != Some(id) { return Some(now + Duration::from_millis(5)) }
        self.line.retain(|x| x.0 != id);
        self.went.push_back(now);
        if self.went.len() > self.most { self.went.pop_front(); }
        None
    }
}
/// A place among those who wait. Whoever gives up leaves it.
struct Place<'a>(&'a Mutex<Lane>, u64);
impl Drop for Place<'_> { fn drop(&mut self) { lock(self.0).line.retain(|x| x.0 != self.1) } }
/// While this exists, that request goes before the others, whoever asked for it first.
struct Eager<'a>(&'a Mutex<Lane>, String);
impl<'a> Eager<'a> { fn new(l: &'a Mutex<Lane>, path: String) -> Self { *lock(l).eager.entry(path.clone()).or_default() += 1; Eager(l, path) } }
impl Drop for Eager<'_> { fn drop(&mut self) { let mut l = lock(self.0); if let Some(n) = l.eager.get_mut(&self.1) { *n -= 1; if *n == 0 { l.eager.remove(&self.1); } } } }
/// What the exchange says about its answer: how old it is, and how long it stays the same.
fn age(h: &reqwest::header::HeaderMap) -> (f64, f64) {
    let n = |s: &str| s.trim().parse::<f64>().ok().filter(|x| (0.0..=600.0).contains(x));
    let old = h.get("age").and_then(|v| n(v.to_str().ok()?)).unwrap_or(0.0);
    let most = h.get("cache-control").and_then(|v| v.to_str().ok()?.split(',').find_map(|p| n(p.trim().strip_prefix("max-age=")?))).unwrap_or(0.0);
    (old, (most - old).max(0.0))
}
/// A copy can have the time it was made or the time it was sent, so anything between the two is right.
fn ahead(now: i64, date: i64, old: f64) -> i64 { let late = now - date; if late > 0 { (late - (old * 1000.0) as i64).max(0) } else { late } }
/// The latest price of each market with its time, and when each game starts.
#[derive(Default)]
struct Known { prices: HashMap<String, (Option<f64>, i64)>, starts: HashMap<String, (i64, bool)>, /* what each side cost last */ tops: HashMap<String, (Best, i64)>, /* every game as the last answer had it, with its score */ games: HashMap<String, Event>, /* the last good list of each kind and when it came, the kinds that failed since, and when a page first asked */ lists: HashMap<&'static str, (Arc<Vec<Event>>, i64)>, away: Vec<&'static str>, asked: i64 }
impl Known { fn price(&mut self, slug: &str, b: Best, at: i64) { if self.prices.len() > 20_000 { self.prices.clear() } if self.prices.get(slug).is_none_or(|x| x.1 <= at) { self.prices.insert(slug.into(), (middle(b), at)); if self.tops.len() > 20_000 { self.tops.clear() } self.tops.insert(slug.into(), (b, at)); } } }
/// Copies share the same speed limits and the same answers.
#[derive(Clone)]
pub struct Market {
    http: reqwest::Client, base: String, pub pace: f64, /* lists, and single markets */ lanes: Arc<[Mutex<Lane>; 2]>,
    events: Cache<Vec<Event>>, extras: Cache<Vec<Line>>, books: Cache<Book>, ends: Cache<Value>,
    /* which list each market came in, and those lists again when someone needs the price of this second */ from: Arc<Mutex<HashMap<String, String>>>, fresh: Cache<HashMap<String, Best>>,
    /* what the last answers said, for whoever may not ask */ seen: Arc<Mutex<Known>>, /* how far ahead of the exchange's this computer's clock is, in milliseconds */ off: Arc<AtomicI64>,
}
impl Market {
    pub fn new() -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(12)).redirect(reqwest::redirect::Policy::none()).user_agent(place::AGENT).build().expect("could not start");
        Market { http, base: place::public(), pace: place::pace(), // Their documentation says 25 a second. For single markets they stop answering after about 8 in 10 seconds, and with a little more than 10 the end of one round never counts with the next.
            lanes: Arc::new([Lane::new(5, 1.0), Lane::new(6, 11.5)]), events: Cache::default(), extras: Cache::default(), books: Cache::default(), ends: Cache::default(), from: Arc::default(), fresh: Cache::default(), seen: Arc::default(), off: Arc::default() }
    }
    pub fn secs(&self, s: f64) -> Duration { Duration::from_secs_f64(s * self.pace) }
    /// How far ahead this computer's clock is. Games start by the clock, so a wrong one has to be said.
    pub fn off(&self) -> i64 { self.off.load(Relaxed) }
    /// A list of games. Its prices and starts are remembered, so nobody has to ask for them again.
    async fn list(&self, path: String) -> Res<Value> {
        let league = path.split('/').nth(3).unwrap_or("").to_string();
        let (v, old, _) = self.dated(path).await?;
        let (at, mut k) = (tempo::now() - self.secs(old).as_millis() as i64, lock(&self.seen));
        for (slug, b) in best(&v) { k.price(&slug, b, at) }
        if k.starts.len() > 20_000 { k.starts.clear() }
        k.starts.extend(starts(&v));
        // The same answer has the score, so nobody asks for it.
        if let Some(c) = CATS.iter().find(|c| c.leagues.contains(&league.as_str())) {
            if k.games.len() > 5000 { k.games.clear() }
            for mut g in v["events"].as_array().into_iter().flatten().filter_map(|e| parse_event(e, c, &league, true)).filter(|g| g.game) { g.lines[0].desc.clear(); for t in [&g.lines[0].long, &g.lines[0].short] { crate::faces::learn(c.id, t) } k.games.insert(g.id.clone(), g); }
        }
        Ok(v)
    }
    /// A game as the last list had it, score and all. It never asks for anything.
    pub fn game(&self, id: &str) -> Option<Event> { lock(&self.seen).games.get(id).cloned() }
    /// What a side costs right now, as the last answer had it, and when that was.
    pub fn costs(&self, slug: &str, long: bool) -> Option<(f64, i64)> { let ((bid, ask), at) = *lock(&self.seen).tops.get(slug)?; Some((if long { ask? } else { round(1.0 - bid?) }, at)) }
    /// The last list of one kind, for a page that doesn't wait. A new one is on its way if it's old. Err(true): the exchange didn't answer. Err(false): nothing came yet.
    pub fn ready(&self, c: &'static Cat) -> Result<Arc<Vec<Event>>, bool> {
        let (was, now) = (lock(&self.seen).lists.get(c.id).cloned(), tempo::now());
        let old = |secs: f64| was.as_ref().is_none_or(|x| now - x.1 >= self.secs(secs).as_millis() as i64);
        if old(60.0) { let m = self.clone(); tokio::spawn(async move { if m.events(c).await.is_err() { let mut k = lock(&m.seen); if !k.away.contains(&c.id) { k.away.push(c.id) } } }); }
        if old(900.0) { return Err(lock(&self.seen).away.contains(&c.id)) }
        was.map(|x| x.0).ok_or(false)
    }
    /// Why a page has nothing to show. None: it only just asked.
    pub fn quiet(&self, away: bool) -> Option<&'static str> {
        let (mut k, now) = (lock(&self.seen), tempo::now());
        if k.asked == 0 { k.asked = now }
        if away { Some(crate::welcome::AWAY) } else { (now - k.asked > 4000).then_some(crate::welcome::SLOW) }
    }
    /// Everything about one market that a page can show without waiting, and whether that's all of it.
    pub fn at_hand(&self, c: &str, id: &str, slug: &str) -> Option<(Event, Line, Arc<Book>, bool)> {
        let (list, at) = lock(&self.seen).lists.get(c).cloned()?;
        if tempo::now() - at >= self.secs(900.0).as_millis() as i64 { return None }
        let mut e = list.iter().find(|e| e.id == id)?.clone();
        let more = self.extras.last(id);
        if let Some(Ok(l)) = more.as_ref().map(|x| &x.0) { e.lines.extend(l.iter().cloned()) }
        let l = e.lines.iter().find(|l| l.slug == slug)?.clone();
        let (top, book) = (lock(&self.seen).tops.get(slug).copied(), self.books.last(slug).filter(|x| x.1 < self.secs(60.0)).and_then(|x| x.0.ok()));
        // A price from the lists that's a while old: the new one is on its way, so the page looks again in a second.
        let whole = book.is_some() && (more.is_some() || !e.game) && !(self.shared(slug) && top.is_none_or(|t| tempo::now() - t.1 > self.secs(8.0).as_millis() as i64));
        let b = match (book, top) { (Some(b), Some((t, at))) if at > b.at => Arc::new(b.trim(t)), (Some(b), _) => b,
            // Only the best price of each side. How many are there comes in a moment, and nothing is bought from this page.
            (None, t) => { let (bid, ask) = t.map_or((l.bid, l.ask), |t| t.0); ask.or(bid)?; Arc::new(Book { bids: bid.map(|p| (p, 1.0)).into_iter().collect(), asks: ask.map(|p| (p, 1.0)).into_iter().collect(), open: true, at, ..Book::default() }) } };
        Some((e, l, b, whole))
    }
    fn keep(&self, c: &'static Cat, l: &[Event]) { let mut k = lock(&self.seen); k.lists.insert(c.id, (Arc::new(l.to_vec()), tempo::now())); k.away.retain(|x| *x != c.id); }
    /// Does its price come in a list with others?
    pub fn shared(&self, slug: &str) -> bool { lock(&self.from).contains_key(slug) }
    /// What the last answers said about a market. It never asks for anything, and with a wrong clock nobody can say what came before the start.
    pub fn glance(&self, event: &str, slug: &str) -> Option<Glance> {
        if self.off().abs() > 120_000 { return None }
        let k = lock(&self.seen);
        let ((mid, at), (start, live)) = (*k.prices.get(slug)?, *k.starts.get(event)?);
        Some(Glance { mid, at, start, live })
    }
    async fn ask(&self, path: String) -> Res<Value> { Ok(self.dated(path).await?.0) }
    /// An answer, how old it already was, and how long it stays the same, both in seconds.
    async fn dated(&self, path: String) -> Res<(Value, f64, f64)> {
        let lane = &self.lanes[path.starts_with("/v1/markets/") as usize];
        for last in [false, false, true] {
            let me = { let id = lock(lane).join(&path); Place(lane, id) };
            loop { let at = lock(lane).turn(me.1, Instant::now(), self.pace); match at { Some(t) => tokio::time::sleep_until(t).await, None => break } }
            let r = self.http.get(format!("{}{path}", self.base)).send().await.map_err(|e| e.without_url().to_string())?;
            if r.status().as_u16() == 429 && !last {
                let s = r.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse::<f64>().ok()).unwrap_or(10.0).clamp(1.0, 60.0);
                lock(lane).shut = Some(Instant::now() + self.secs(s));
                continue
            }
            if !r.status().is_success() { return Err(format!("status {}", r.status().as_u16())) }
            let (old, same) = age(r.headers());
            if let Some(t) = r.headers().get("date").and_then(|v| tempo::rfc(v.to_str().ok()?)) { self.off.store(ahead(tempo::now(), t, old), Relaxed) }
            return Ok((r.json().await.map_err(|e| e.without_url().to_string())?, old, same))
        }
        Err("busy".into())
    }
    pub async fn events(&self, c: &'static Cat) -> Res<Arc<Vec<Event>>> {
        self.events.get(c.id, self.secs(60.0), || async {
            let (mut out, now): (Vec<Event>, i64) = (vec![], tempo::now());
            if c.leagues.is_empty() {
                let v = self.ask(format!("/v1/events?limit=60&active=true&closed=false&categories={}&orderBy=volume&orderDirection=desc", c.id)).await?;
                out.extend(v["events"].as_array().into_iter().flatten().filter_map(|e| parse_event(e, c, "", false)).filter(|e| e.end.is_none_or(|t| t >= now)));
                // Markets that are still undecided come first.
                out.sort_by_key(|e| !e.lines.iter().any(Line::open));
                self.keep(c, &out);
                return Ok(out);
            }
            let mut fail = None;
            for l in c.leagues {
                // A college Saturday has more games than fit in one answer, so keep asking until tomorrow is in.
                for page in 0..5 {
                    let path = format!("/v2/leagues/{l}/events?limit={PAGE}{}", if page > 0 { format!("&offset={}", page * PAGE) } else { String::new() });
                    match self.list(path.clone()).await {
                        Ok(v) => {
                            let all = v["events"].as_array().map_or(&[][..], |a| a);
                            { let mut f = lock(&self.from); if f.len() > 20_000 { f.clear() } for k in best(&v).into_keys() { f.insert(k, path.clone()); } }
                            let last = all.iter().filter_map(|e| e["startTime"].as_str().and_then(tempo::iso)).max();
                            out.extend(all.iter().filter_map(|e| parse_event(e, c, l, false)).filter(|e| e.start > now - 6 * 3_600_000));
                            if all.len() < PAGE || last.is_none_or(|t| t > now + 30 * 3_600_000) { break }
                        }
                        Err(e) => { fail = Some(e); break }
                    }
                }
            }
            if let (true, Some(e)) = (out.is_empty(), fail) { return Err(e) }
            tidy(&mut out);
            self.keep(c, &out);
            Ok(out)
        }).await
    }
    pub async fn event(&self, c: &str, id: &str) -> Res<Event> { self.events(cat(c).ok_or("We don’t have that category.")?).await.map_err(|_| "We can’t reach Polymarket’s prices right now. Try again in a moment.")?.iter().find(|e| e.id == id).cloned().ok_or("This market isn’t listed anymore.".into()) }
    /// Same, with spreads and totals. Without them there's still the winner.
    pub async fn full(&self, c: &str, id: &str) -> Res<Event> {
        let mut e = self.event(c, id).await?;
        let sport = match e.league.as_str() { "nba" | "cbb" => "basketball", "nfl" | "cfb" => "football", "nhl" => "hockey", _ => return Ok(e) };
        if !e.game || e.over() { return Ok(e) }
        let more = self.extras.get(id, self.secs(30.0), || async { Ok(extra(&e, &self.ask(format!("/v1/events?limit=1&slug={id}&sportsMarketTypes={sport}_team_full_game_spread&sportsMarketTypes={sport}_team_full_game_total")).await?)) }).await;
        if let Ok(l) = more { e.lines.extend(l.iter().cloned()) }
        Ok(e)
    }
    pub async fn book(&self, slug: &str, ttl: f64) -> Res<Arc<Book>> {
        if !plain(slug) { return Err("Unknown market.".into()) }
        let ttl = self.secs(ttl);
        // The exchange hands out the same copy for half a minute. Asking again sooner brings nothing new.
        self.books.keep(slug, |b| b.map_or(ttl.min(Duration::from_secs(2)), |b| ttl.max(b.same)), || async {
            let (v, old, same) = self.dated(format!("/v1/markets/{slug}/book")).await?;
            let b = Book { at: tempo::now() - self.secs(old).as_millis() as i64, same: self.secs(if same > 0.0 { same + 0.5 } else { 0.0 }), ..Book::parse(&v)? };
            lock(&self.seen).price(slug, if b.open { (b.bids.first().map(|x| x.0), b.asks.first().map(|x| x.0)) } else { (None, None) }, b.at);
            Ok(b)
        }).await
    }
    /// The best prices of this second. Only the lists of games are that fresh, so there's nothing for other markets.
    async fn best(&self, slug: &str) -> Option<Best> {
        let path = lock(&self.from).get(slug).cloned()?;
        self.fresh.get(&path, self.secs(2.0), || async { Ok(best(&self.list(path.clone()).await?)) }).await.ok()?.get(slug).copied()
    }
    /// The best prices of this second for all of these.
    pub async fn tops(&self, slugs: &[String]) -> Vec<Option<Best>> {
        let mut set = tokio::task::JoinSet::new();
        for (i, slug) in slugs.iter().enumerate() { let (m, slug) = (self.clone(), slug.clone()); set.spawn(async move { (i, m.best(&slug).await) }); }
        let mut l = set.join_all().await;
        l.sort_by_key(|x| x.0);
        l.into_iter().map(|x| x.1).collect()
    }
    /// What's for sale in all of these at one moment, for someone who buys in several at once. The copies can take a while, so they come first. Then the prices of this second take away what's gone since, and nobody gets a price that was over already. Without those there's nothing.
    /// Those lists are always asked for again. One that somebody looked at a second ago would still sell at the prices of that second.
    pub async fn moment(&self, slugs: &[String]) -> Vec<Option<Book>> {
        let _first: Vec<Eager> = slugs.iter().map(|s| Eager::new(&self.lanes[1], format!("/v1/markets/{s}/book"))).collect();
        let mut set = tokio::task::JoinSet::new();
        for (i, slug) in slugs.iter().enumerate() { let (m, slug) = (self.clone(), slug.clone()); set.spawn(async move { (i, m.book(&slug, 5.0).await.ok()) }); }
        let mut l = set.join_all().await;
        l.sort_by_key(|x| x.0);
        let lists: BTreeSet<String> = { let f = lock(&self.from); slugs.iter().filter_map(|s| f.get(s).cloned()).collect() };
        let mut set = tokio::task::JoinSet::new();
        for path in lists { let m = self.clone(); set.spawn(async move { m.list(path).await }); }
        let now: HashMap<String, Best> = set.join_all().await.iter().flatten().flat_map(best).collect();
        l.into_iter().map(|(i, b)| Some(b?.trim(*now.get(&slugs[i])?))).collect()
    }
    /// The book for someone about to buy or sell: without the prices that are gone since its copy was made.
    pub async fn now(&self, slug: &str, ttl: f64) -> Res<Arc<Book>> {
        let _first = Eager::new(&self.lanes[1], format!("/v1/markets/{slug}/book"));
        self.shown(slug, ttl).await
    }
    /// The same for someone who only asks, and waits for their turn.
    pub async fn shown(&self, slug: &str, ttl: f64) -> Res<Arc<Book>> {
        let (b, now) = tokio::join!(self.book(slug, ttl), self.best(slug));
        Ok(match now { Some(x) => Arc::new(b?.trim(x)), None => b? })
    }
    /// For someone who only watches: what's there within a moment. None: it's still on its way, and the next look finds it.
    /// So a long line of requests never keeps an account from betting.
    pub async fn soon<T: Send + 'static>(&self, f: impl Future<Output = T> + Send + 'static) -> Option<T> { tokio::time::timeout(self.secs(2.0).max(Duration::from_millis(500)), tokio::spawn(f)).await.ok()?.ok() }
    pub async fn peek(&self, slug: &str, ttl: f64) -> Option<Res<Arc<Book>>> { let (m, slug) = (self.clone(), slug.to_string()); self.soon(async move { m.book(&slug, ttl).await }).await }
    /// The middle price of a game that people trade right now. One list has every game of its league, so it costs no request of its own.
    async fn listed(&self, slug: &str) -> Option<f64> { middle(self.best(slug).await?) }
    /// What a share of the long side is worth to someone practicing, and whether that's final.
    pub async fn worth(&self, slug: &str) -> Option<(f64, bool)> {
        if let Some(p) = self.listed(slug).await { return Some((p, false)) }
        match self.peek(slug, 5.0).await? { Ok(b) if b.open => crate::orders::fair(&b).map(|p| (p, false)), _ => self.ended(slug).await.map(|p| (p, true)) }
    }
    pub async fn ended(&self, slug: &str) -> Option<f64> { let (m, slug) = (self.clone(), slug.to_string()); self.soon(async move { m.settled(&slug).await }).await? }
    /// Final value of the long side, or None while the market isn't settled.
    pub async fn settled(&self, slug: &str) -> Option<f64> {
        if !plain(slug) { return None }
        let v = self.ends.get(slug, self.secs(50.0), || async { self.ask(format!("/v1/markets/{slug}/settlement")).await }).await.ok()?;
        num(&v["settlement"]).filter(|x| (0.0..=1.0).contains(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn words_from_outside_stay_on_their_line() {
        assert_eq!(clean(" Will it\nrain?\r\n- Bet\t of \u{202E}ti\u{200B}\u{2066} \u{feff} \u{E0041}é🌧️ "), "Will it rain? - Bet of ti é🌧️");
        assert_eq!((text(&json!("a\nb")), text(&json!("\u{200b} "))), (Some("a b".into()), None));
    }
    #[test]
    fn a_price_from_before_the_computer_slept_is_old() {
        let t = Instant::now();
        assert!(since((t, 1000), 1000 + 86_400_000) >= Duration::from_secs(86_400) && since((t, 1000), 0) < Duration::from_secs(5));
    }
    #[test]
    fn both_sides_of_a_book() {
        let b = Book::parse(&json!({"marketData": {"state": "MARKET_STATE_OPEN", "bids": [{"px": {"value": "0.38"}, "qty": "5"}, {"px": {"value": "0.39"}, "qty": "10"}], "offers": [{"px": {"value": "0.41"}, "qty": "7"}], "stats": {"lastTradePx": {"value": "0.40"}, "lastTradeQty": "2", "sharesTraded": "120.50"}}})).unwrap();
        let (l, s) = (b.view(true), b.view(false));
        assert_eq!((l.buy[0], l.sell[0]), ((0.39, 10.0), (0.41, 7.0)));
        assert_eq!((s.buy[0], s.sell.clone()), ((0.59, 7.0), vec![(0.61, 10.0), (0.62, 5.0)]));
        assert_eq!((l.last, s.last, s.traded), (Some(0.40), Some(0.60), 120.5));
        assert_eq!(l.clone().without(0.39, 4.0).buy, vec![(0.39, 6.0), (0.38, 5.0)]);
        assert_eq!(l.without(0.39, 10.0).buy, vec![(0.38, 5.0)]);
        assert!(Book::parse(&json!({})).is_err());
    }
    #[test]
    fn prices_that_are_gone_are_not_for_sale() {
        let b = Book { bids: vec![(0.85, 10.0), (0.84, 5.0)], asks: vec![(0.86, 7.0), (0.87, 9.0)], ..Default::default() };
        // The price fell since that copy: nobody pays 85¢ anymore. What it costs now isn't in the copy, so the old price stays.
        let t = b.trim((Some(0.84), Some(0.85)));
        assert_eq!((t.bids, t.asks.len()), (vec![(0.84, 5.0)], 2));
        // It went up: 86¢ is gone.
        assert_eq!(b.trim((Some(0.86), Some(0.87))).asks, vec![(0.87, 9.0)]);
        // Nobody on one side.
        assert!(b.trim((None, Some(0.86))).bids.is_empty() && b.trim((Some(0.85), None)).asks.is_empty());
        let l = best(&json!({"events": [{"markets": [{"slug": "a", "bestBidQuote": {"value": "0.8400"}, "bestAskQuote": {"value": "1.0000"}}, {"slug": "b"}]}, {}]}));
        assert_eq!((l["a"], l["b"]), ((Some(0.84), None), (None, None)));
    }
    #[test]
    fn the_exchange_says_how_old_an_answer_is() {
        let h = |a: &[(&str, &str)]| { let mut m = reqwest::header::HeaderMap::new(); for (k, v) in a { m.insert(reqwest::header::HeaderName::from_bytes(k.as_bytes()).unwrap(), v.parse().unwrap()); } age(&m) };
        assert_eq!(h(&[("age", "19"), ("cache-control", "public, max-age=30")]), (19.0, 11.0));
        assert_eq!(h(&[("age", "45"), ("cache-control", "max-age=30")]), (45.0, 0.0));
        assert_eq!((h(&[]), h(&[("age", "x"), ("cache-control", "no-store")]), h(&[("age", "1e99")])), ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0)));
    }
    #[test]
    fn an_old_copy_is_not_a_wrong_clock() { assert_eq!([(1_000_000, 1_000_000, 0.0), (1_300_000, 1_000_000, 300.0), (1_300_000, 1_300_000, 300.0), (1_900_000, 1_000_000, 0.0), (0, 900_000, 20.0)].map(|(n, d, o)| ahead(n, d, o)), [0, 0, 0, 900_000, -900_000]) }
    #[test]
    fn never_more_than_so_many_requests_in_so_long() {
        let (l, t, s) = (Lane::new(3, 10.0), Instant::now(), |n: f64| Duration::from_secs_f64(n));
        let mut l = lock(&l);
        let go = |l: &mut Lane, x: f64| { let id = l.join("a"); l.turn(id, t + s(x), 1.0).map(|at| { l.line.clear(); at - t }) };
        assert_eq!([0.0, 0.0, 1.0, 1.0, 9.9, 10.0, 10.0, 10.0].map(|x| go(&mut l, x)), [None, None, None, Some(s(10.0)), Some(s(10.0)), None, None, Some(s(11.0))]);
        // Told to wait: nobody goes before that.
        l.shut = Some(t + s(60.0));
        assert_eq!((go(&mut l, 30.0), go(&mut l, 60.0)), (Some(s(60.0)), None));
    }
    #[test]
    fn an_empty_market_has_no_middle() {
        assert_eq!([(Some(0.40), Some(0.42)), (Some(0.40), Some(0.50)), (Some(0.05), Some(0.99)), (None, Some(0.42))].map(|x| middle(x).map(round)), [Some(0.41), Some(0.45), None, None]);
    }
    #[test]
    fn whoever_bets_goes_before_whoever_watches() {
        let (m, t) = (Lane::new(1, 10.0), Instant::now());
        let at = |n: u64| t + Duration::from_secs(n);
        // Ten agents watch a market each, and one of them wants to bet in the ninth.
        let ids: Vec<u64> = (0..10).map(|i| lock(&m).join(&format!("m{i}"))).collect();
        let bet = Eager::new(&m, "m8".into());
        let again = Eager::new(&m, "m8".into());
        assert!(lock(&m).turn(ids[0], t, 1.0).is_some() && lock(&m).turn(ids[8], t, 1.0).is_none());
        (drop(bet), assert!(lock(&m).eager.len() == 1), drop(again));
        // Then the oldest, and nobody waits behind someone who gave up.
        drop(Place(&m, ids[0]));
        assert!(lock(&m).turn(ids[2], at(10), 1.0).is_some() && lock(&m).turn(ids[1], at(10), 1.0).is_none() && lock(&m).turn(ids[2], at(11), 1.0) == Some(at(20)));
    }
    #[test]
    fn games_and_sides() {
        let side = |n: &str, long: bool, o: &str| json!({"long": long, "description": n, "team": {"name": format!("City {n}"), "alias": n, "ordering": o, "logo": "https://x/y.png"}});
        let e = json!({"slug": "nba-a-b", "title": "A vs. B", "startTime": "2026-12-24T00:00:00Z", "markets": [{"slug": "aec-a-b", "bestBidQuote": {"value": "0.39"}, "bestAskQuote": {"value": "0.41"}, "marketSides": [side("Hornets", true, "away"), side("Magic", false, "home")]}]});
        let g = parse_event(&e, cat("nba").unwrap(), "nba", false).unwrap();
        assert_eq!((g.title.as_str(), g.game, g.lines[0].tick), ("Hornets at Magic", true, 0.01));
    }
    /// A side the way the exchange writes it: (what it says, full name, short name, home or away, record).
    fn side(long: bool, t: (&str, &str, &str, &str, &str)) -> Value { json!({"long": long, "description": t.0, "team": {"name": t.1, "alias": t.1, "safeName": t.2, "ordering": t.3, "record": t.4, "displayAbbreviation": "ABC", "color": {"light": "#1D98B9", "dark": "#0096AE"}}}) }
    fn market(slug: &str, kind: &str, a: Value, b: Value) -> Value { json!({"slug": slug, "marketType": kind, "titleShort": "x", "bestBidQuote": {"value": "0.39"}, "bestAskQuote": {"value": "0.41"}, "marketSides": [a, b]}) }
    fn event(slug: &str, start: &str, more: Value, markets: Vec<Value>) -> Value { let mut v = json!({"slug": slug, "title": "A vs. B", "startTime": start, "markets": markets}); v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); v }
    const CHA: (&str, &str, &str, &str, &str) = ("Hornets", "Charlotte Hornets", "Hornets", "away", "14-15");
    const ORL: (&str, &str, &str, &str, &str) = ("Magic", "Orlando Magic", "Magic", "home", "17-12");
    fn game(more: Value) -> Event { parse_event(&event("nba-cha-orl", "2026-12-24T00:00:00Z", more, vec![market("aec-nba-cha-orl", "moneyline", side(true, CHA), side(false, ORL))]), cat("nba").unwrap(), "nba", true).unwrap() }
    #[test]
    fn the_game_is_who_wins_even_when_a_spread_comes_first() {
        let e = event("nba-cha-orl", "2026-12-24T00:00:00Z", json!({}), vec![market("asc-nba-cha-orl-pos-3pt5", "spread", side(true, ("+3.50", CHA.1, CHA.2, "away", "")), side(false, ("-3.50", ORL.1, ORL.2, "home", ""))), market("aec-nba-cha-orl", "moneyline", side(true, CHA), side(false, ORL))]);
        let g = parse_event(&e, cat("nba").unwrap(), "nba", false).unwrap();
        let l = &g.lines[0];
        assert_eq!((g.lines.len(), l.slug.as_str(), l.kind(), g.title.as_str()), (1, "aec-nba-cha-orl", LineKind::Winner, "Hornets at Magic"));
        assert_eq!((l.long.name.as_str(), l.long.home, l.long.record.as_deref(), l.short.name.as_str(), l.short.home), ("Hornets", false, Some("14-15"), "Magic", true));
        assert_eq!((l.long.tag.as_deref(), l.long.color.as_ref().map(|c| c[0].as_str())), (Some("ABC"), Some("#1D98B9")));
    }
    #[test]
    fn scores_belong_to_the_right_team() {
        let points = |g: &Event| (g.lines[0].long.points, g.lines[0].short.points);
        let g = game(json!({"score": "54-41", "period": "Q2", "elapsed": "4:12", "live": true, "ended": false, "teams": [{"name": CHA.1}, {"name": ORL.1}]}));
        assert_eq!((points(&g), g.period.as_deref(), g.over()), ((Some(54), Some(41)), Some("Q2 4:12"), false));
        // If the exchange ever lists the home team first, the score turns around with it.
        assert_eq!(points(&game(json!({"score": "41-54", "live": true, "period": "Q2", "teams": [{"name": ORL.1}, {"name": CHA.1}]}))), (Some(54), Some(41)));
        let g = game(json!({"score": "108-109", "period": "VFT", "live": false, "ended": true, "closed": true}));
        assert_eq!((points(&g), g.period.as_deref(), g.over()), ((Some(108), Some(109)), Some("Final"), true));
        assert_eq!(game(json!({"score": "118-115", "period": "AOT", "ended": true})).period.as_deref(), Some("Final, overtime"));
        assert_eq!(game(json!({"score": "50-50", "period": "HT", "elapsed": "", "live": true})).period.as_deref(), Some("HT"));
        // Before the start the exchange says 0-0, which isn't a score.
        let g = game(json!({"score": "0-0", "period": "NS", "live": false, "ended": false}));
        assert_eq!((points(&g), g.score.as_deref(), g.period.as_deref()), ((None, None), None, None));
    }
    #[test]
    fn colleges_go_by_their_school() {
        let g = |start: &str, league: &'static str| parse_event(&event("g", start, json!({}), vec![market("aec-g", "moneyline", side(true, ("Hoyas", "Georgetown", "Georgetown", "away", "16-18")), side(false, ("Huskies", "Connecticut", "UConn", "home", "9-2")))]), cat("cbb").unwrap(), league, false).unwrap();
        let e = g("2026-12-24T00:00:00Z", "cbb");
        // 34 games by December are last season's, 11 are this one's.
        assert_eq!((e.title.as_str(), e.lines[0].long.record.as_deref(), e.lines[0].short.record.as_deref()), ("Georgetown at UConn", None, Some("9-2")));
        assert_eq!(g("2027-03-10T00:00:00Z", "cbb").lines[0].long.record.as_deref(), Some("16-18"));
        // Bowl games are nobody's home.
        assert_eq!((g("2027-01-01T21:00:00Z", "cfb").title.as_str(), g("2026-11-07T21:00:00Z", "cfb").title.as_str()), ("Hoyas vs. Huskies", "Hoyas at Huskies"));
    }
    #[test]
    fn soccer_has_three_results() {
        let (a, b) = (("Yes", "Aston Villa FC", "Aston Villa", "home", ""), ("Yes", "AFC Bournemouth", "", "away", ""));
        let no = |t: (&'static str, &'static str, &'static str, &'static str, &'static str)| ("No", t.1, t.2, t.3, t.4);
        let mut e = event("epl-ast-bou", "2026-12-26T12:30:00Z", json!({}), vec![market("atc-ast", "drawable_outcome", side(true, a), side(false, no(a))), market("atc-draw", "drawable_outcome", json!({"long": true, "description": "Yes"}), json!({"long": false, "description": "No"})), market("atc-bou", "drawable_outcome", side(true, b), side(false, no(b)))]);
        e["title"] = json!("Aston Villa FC vs. AFC Bournemouth");
        let g = parse_event(&e, cat("epl").unwrap(), "epl", false).unwrap();
        assert_eq!((g.title.as_str(), g.game, g.sport()), ("Aston Villa vs. Bournemouth", false, true));
        assert_eq!(g.lines.iter().map(|l| (l.name.as_str(), l.long.name.as_str(), l.short.name.as_str())).collect::<Vec<_>>(), [("Aston Villa", "Yes", "No"), ("Draw", "Yes", "No"), ("Bournemouth", "Yes", "No")]);
    }
    #[test]
    fn spreads_and_totals_name_the_right_side() {
        let g = game(json!({}));
        let spread = |slug: &str, a: &str, b: &str| { let mut m = market(slug, "spread", side(true, (a, CHA.1, CHA.2, "away", "")), side(false, (b, ORL.1, ORL.2, "home", ""))); m["marketSides"].as_array_mut().unwrap().reverse(); m };
        let total = |slug: &str, a: &str, b: &str| market(slug, "total", json!({"long": true, "description": a}), json!({"long": false, "description": b}));
        let l = extra(&g, &json!({"events": [{"markets": [
            total("tsc-nba-cha-orl-207pt5", "Over", "Under"), spread("asc-nba-cha-orl-pos-3pt5", "+3.50", "-3.50"), spread("asc-nba-cha-orl-neg-1pt5", "-1.50", "+1.50"),
            // The slug says one thing and the sides another, a total the wrong way around, and something we don't know.
            spread("asc-nba-cha-orl-pos-5pt5", "-5.50", "+5.50"), total("tsc-nba-cha-orl-210pt5", "Under", "Over"), total("xyz-nba-cha-orl-1pt5", "Over", "Under"), total("tsc-nfl-a-b-total-40pt5", "Over", "Under"),
        ]}]}));
        assert_eq!(l.iter().map(|l| (l.kind(), l.points().unwrap(), l.long.name.as_str(), l.short.name.as_str())).collect::<Vec<_>>(), [
            (LineKind::Spread, -1.5, "Hornets −1.5", "Magic +1.5"), (LineKind::Spread, 3.5, "Hornets +3.5", "Magic −3.5"), (LineKind::Total, 40.5, "Over 40.5", "Under 40.5"), (LineKind::Total, 207.5, "Over 207.5", "Under 207.5")]);
        assert_eq!((l[1].name.as_str(), l[0].name.as_str(), l[3].name.as_str()), ("Spread, Magic −3.5", "Spread, Hornets −1.5", "Total points, 207.5"));
    }
    #[test]
    fn two_games_on_one_day_say_which_is_which() {
        let at = |id: &str, t: &str| { let mut e = game(json!({})); e.id = id.into(); e.start = tempo::iso(t).unwrap(); e };
        let mut l = vec![at("c", "2026-12-25T00:00:00Z"), at("b", "2026-12-24T01:00:00Z"), at("a", "2026-12-23T18:00:00Z")];
        tidy(&mut l);
        assert_eq!(l.iter().map(|e| (e.id.as_str(), e.title.as_str())).collect::<Vec<_>>(), [("a", "Hornets at Magic, game 1"), ("b", "Hornets at Magic, game 2"), ("c", "Hornets at Magic")]);
    }
}
