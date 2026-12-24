//! Live prices from the public Polymarket US feed, read straight from the exchange by this computer. No key goes with these.
use crate::{exchange::LISTED, place, time as tempo};
use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, future::Future, sync::{Arc, Mutex, MutexGuard, PoisonError}, time::Duration};
use tokio::time::Instant;

/// Anything under this is rounding, not shares or money.
pub const EPS: f64 = 1e-6;
pub type Res<T> = Result<T, String>;
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(PoisonError::into_inner) }

type Slot<T> = Arc<tokio::sync::Mutex<Option<(Instant, Res<Arc<T>>)>>>;
pub struct Cache<T>(Arc<Mutex<HashMap<String, Slot<T>>>>);
impl<T> Default for Cache<T> { fn default() -> Self { Cache(Arc::default()) } }
impl<T> Clone for Cache<T> { fn clone(&self) -> Self { Cache(self.0.clone()) } }
impl<T> Cache<T> {
    /// People asking for the same thing at the same time wait for one request.
    pub async fn get<F: Future<Output = Res<T>>>(&self, key: &str, ttl: Duration, f: impl FnOnce() -> F) -> Res<Arc<T>> {
        let slot = {
            let mut m = lock(&self.0);
            if m.len() > 4000 { m.retain(|_, s| Arc::strong_count(s) > 1 || s.try_lock().is_ok_and(|x| x.as_ref().is_some_and(|x| x.0.elapsed() < Duration::from_secs(600)))) }
            m.entry(key.into()).or_default().clone()
        };
        let mut s = slot.lock().await;
        if let Some((t, r)) = &*s && t.elapsed() < if r.is_ok() { ttl } else { ttl.min(Duration::from_secs(2)) } { return r.clone() }
        let r = f().await.map(Arc::new);
        *s = Some((Instant::now(), r.clone()));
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
pub(crate) fn text(v: &Value) -> Option<String> { v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(Into::into) }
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
pub struct Book { pub bids: Vec<(f64, f64)>, pub asks: Vec<(f64, f64)>, pub last: Option<f64>, /* shares ever traded there */ pub traded: f64, pub open: bool }
/// The same book seen from the side being bought.
#[derive(Clone, Debug, Default)]
pub struct View { pub buy: Vec<(f64, f64)>, pub sell: Vec<(f64, f64)>, pub last: Option<f64>, pub traded: f64, pub open: bool }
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
        Ok(Book { bids, asks, last: num(&s["lastTradePx"]).filter(|p| *p > 0.0), traded: num(&s["sharesTraded"]).unwrap_or(0.0), open: d["state"] == "MARKET_STATE_OPEN" })
    }
    pub fn mid(&self) -> Option<f64> { Some((self.bids.first()?.0 + self.asks.first()?.0) / 2.0) }
    pub fn view(&self, long: bool) -> View {
        let flip = |l: &[(f64, f64)]| l.iter().map(|x| (round(1.0 - x.0), x.1)).collect();
        let (buy, sell) = if long { (self.bids.clone(), self.asks.clone()) } else { (flip(&self.asks), flip(&self.bids)) };
        View { buy, sell, last: self.last.map(|p| if long { p } else { round(1.0 - p) }), traded: self.traded, open: self.open }
    }
}

/// Copies share the same speed limit and the same answers.
#[derive(Clone)]
pub struct Market { http: reqwest::Client, base: String, pub pace: f64, next: Arc<tokio::sync::Mutex<Instant>>, events: Cache<Vec<Event>>, extras: Cache<Vec<Line>>, books: Cache<Book>, ends: Cache<Value> }
impl Market {
    pub fn new() -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(12)).user_agent(place::AGENT).build().expect("could not start");
        Market { http, base: place::public(), pace: place::pace(), next: Arc::new(tokio::sync::Mutex::new(Instant::now())), events: Cache::default(), extras: Cache::default(), books: Cache::default(), ends: Cache::default() }
    }
    pub fn secs(&self, s: f64) -> Duration { Duration::from_secs_f64(s * self.pace) }
    /// At most 10 public requests a second. With the 9 signed ones that's under the 25 they allow.
    async fn ask(&self, path: String) -> Res<Value> {
        let at = { let mut n = self.next.lock().await; let at = (*n).max(Instant::now()); *n = at + Duration::from_millis(100); at };
        tokio::time::sleep_until(at).await;
        let r = self.http.get(format!("{}{path}", self.base)).send().await.map_err(|e| e.without_url().to_string())?;
        if !r.status().is_success() { return Err(format!("status {}", r.status().as_u16())) }
        r.json().await.map_err(|e| e.without_url().to_string())
    }
    pub async fn events(&self, c: &'static Cat) -> Res<Arc<Vec<Event>>> {
        self.events.get(c.id, self.secs(60.0), || async {
            let (mut out, now): (Vec<Event>, i64) = (vec![], tempo::now());
            if c.leagues.is_empty() {
                let v = self.ask(format!("/v1/events?limit=60&active=true&closed=false&categories={}&orderBy=volume&orderDirection=desc", c.id)).await?;
                out.extend(v["events"].as_array().into_iter().flatten().filter_map(|e| parse_event(e, c, "", false)).filter(|e| e.end.is_none_or(|t| t >= now)));
                // Markets that are still undecided come first.
                out.sort_by_key(|e| !e.lines.iter().any(Line::open));
                return Ok(out);
            }
            let mut fail = None;
            for l in c.leagues {
                // A college Saturday has more games than fit in one answer, so keep asking until tomorrow is in.
                for page in 0..5 {
                    match self.ask(format!("/v2/leagues/{l}/events?limit={PAGE}{}", if page > 0 { format!("&offset={}", page * PAGE) } else { String::new() })).await {
                        Ok(v) => {
                            let all = v["events"].as_array().map_or(&[][..], |a| a);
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
            Ok(out)
        }).await
    }
    pub async fn event(&self, c: &str, id: &str) -> Res<Event> { self.events(cat(c).ok_or("We don’t have that category.")?).await?.iter().find(|e| e.id == id).cloned().ok_or("This market isn’t listed anymore.".into()) }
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
        self.books.get(slug, self.secs(ttl), || async { Book::parse(&self.ask(format!("/v1/markets/{slug}/book")).await?) }).await
    }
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
