//! Running a league: when the sheet is made, who is asked, what that may cost, and what's on disk before anything else happens.
//! The rules are in league.rs, the AI services in brains.rs and the pages in table.rs. Nothing in here can reach an account or send an order.
use crate::{brains::{self, Bill, Fault, Line, Model, TYPICAL, micro}, league::{self, ASK, Answer, Came, Card, Game, Kind, Player, Result_, Round, Row, SEATS, Season}, market::{Cache, cat, lock}, office::{App, LATER, Out, Press, no, read, say, write}, orders::{Target, money}, passkey::secret, place, players::plain, results, time, vault::Secret};
use axum::{Json, Router, extract::{Path, State}, response::IntoResponse, routing::post};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::{BTreeMap, BTreeSet, HashMap}, sync::{Arc, Mutex}, time::Duration};

const FILE: &str = "league.json";
/// How long everyone has to answer, how soon the first game on a sheet may start, and when to try again after Polymarket gave us nothing. In seconds.
const WINDOW: f64 = 600.0;
const LEAD: f64 = 900.0;
const AGAIN: f64 = 300.0;
/// The sports that have a winner in every game.
pub const SPORTS: [&str; 6] = ["nba", "nfl", "nhl", "mlb", "cfb", "cbb"];
/// When the sheet can be made, in minutes after midnight in New York.
pub const TIMES: [u32; 5] = [600, 720, 840, 960, 1080];

/// Real money, in millionths of a dollar. `held`: the most that questions without a bill yet can cost.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Purse { pub spent: u64, #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] held: BTreeMap<String, u64> }
impl Purse { pub fn all(&self) -> u64 { self.spent + self.held.values().sum::<u64>() } }
/// Which of the person's own agents a player is: a program that's connected to the app, by what it calls itself, or the one with this account under Your agents.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Who { Program(String), Seat(String) }
/// The season, which anyone may see, and next to it what only this computer needs. There's no key in here.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Desk { v: u32, pub season: Season, #[serde(default)] pub paused: bool, /* the most a day may cost */ pub limit: u64, /* whom to ask for each player */ #[serde(default)] pub lines: BTreeMap<String, Line>, /* players we don't ask anymore, and why */ #[serde(default)] pub stopped: BTreeMap<String, String>, /* by day */ #[serde(default)] pub days: BTreeMap<String, Purse>, /* the services, or addresses, that have a key in the password store */ #[serde(default)] pub keys: BTreeSet<String>, /* the players that hand in by themselves, and who they are */ #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub agents: BTreeMap<String, Who>, /* programs that connected to the app, by what they call themselves */ #[serde(default, skip_serializing_if = "Vec::is_empty")] pub seen: Vec<String> }
impl Default for Desk { fn default() -> Self { Desk { v: 1, season: Season::new(secret()[..12].into()), paused: false, limit: 1_000_000, lines: BTreeMap::new(), stopped: BTreeMap::new(), days: BTreeMap::new(), keys: BTreeSet::new(), agents: BTreeMap::new(), seen: vec![] } } }
/// Real money in words: 1.2¢, 19¢, $1.20. It's rounded up, because it's what someone pays.
pub fn cost(m: u64) -> String { let c = m as f64 / 10_000.0; if m == 0 { "nothing".into() } else if c < 0.1 { "under 0.1¢".into() } else if c <= 9.9 { format!("{}¢", (c * 10.0 - 1e-6).ceil() / 10.0) } else if c <= 99.0 { format!("{}¢", (c - 1e-6).ceil()) } else { money((c - 1e-6).ceil() / 100.0) } }

impl Desk {
    /// Answers are still coming.
    pub fn open(&self) -> bool { self.season.last().is_some_and(|r| r.seal.is_empty()) }
    fn asked(&self) -> impl Iterator<Item = &Line> { self.season.playing().filter(|p| !self.stopped.contains_key(&p.id)).filter_map(|p| self.lines.get(&p.id)) }
    /// What a day has to have room for with these players, the most it can cost, and what it usually does.
    pub fn most(&self) -> u64 { self.asked().map(|l| l.most(TYPICAL)).sum() }
    pub fn worst(&self) -> u64 { self.asked().map(|l| l.day(TYPICAL)).sum::<u64>().min(self.limit) }
    pub fn usual(&self) -> u64 { self.asked().map(|l| l.usual(TYPICAL)).sum() }
    pub fn spent(&self) -> u64 { self.days.values().map(Purse::all).sum() }
    /// Put the most a question can cost aside. False: with it the day could pass its limit, so it isn't asked.
    fn hold(&mut self, day: &str, id: &str, most: u64) -> bool {
        if most == 0 { return true }
        let p = self.days.entry(day.into()).or_default();
        if p.all() + most > self.limit { return false }
        p.held.insert(id.into(), most);
        true
    }
    /// Room for a second question to the same player. What its first answer cost stays in what's put aside, so the day still adds up if the app stops here. False: the day could pass its limit, or that bill was too high already.
    fn hold_more(&mut self, day: &str, id: &str, first: u64, most: u64) -> bool {
        if first + most == 0 { return true }
        let p = self.days.entry(day.into()).or_default();
        let was = p.held.get(id).copied().unwrap_or(0);
        if first > was || p.all() - was + first + most > self.limit { return false }
        p.held.insert(id.into(), first + most);
        true
    }
    /// The bill takes the place of what was put aside. One that nobody can tell us counts as the most it can be, and one over that ends the questions to this player.
    fn paid(&mut self, day: &str, id: &str, bill: Bill) -> u64 {
        let most = self.days.get_mut(day).and_then(|p| p.held.remove(id)).unwrap_or(0);
        let real = match bill { Bill::Nothing => 0, Bill::Cost(c) => micro(c), Bill::Unsaid => most };
        if real > 0 { self.days.entry(day.into()).or_default().spent += real }
        if real > most { self.stopped.insert(id.into(), format!("One answer cost {}, and at its price it couldn’t be more than {}. We don’t ask it again until you say so.", cost(real), cost(most))); }
        real
    }
    /// The app stopped in the middle of a round. Nobody is asked a second time, and what we can't know counts as the most.
    fn mend(&mut self, now: i64) {
        const WHY: &str = "The app stopped before this answer was written down.";
        for p in self.days.values_mut() {
            for (id, most) in std::mem::take(&mut p.held) {
                p.spent += most;
                let r = self.season.rounds.last_mut().filter(|r| r.seal.is_empty() && self.season.players.iter().any(|x| x.id == id) && !r.card.answers.iter().any(|a| a.player == id));
                if let Some(r) = r { r.card.answers.push(Answer { player: id, at: now, came: Came::Silent, note: WHY.into(), picks: vec![], spent: most }) }
            }
        }
        self.season.close(now, WHY);
    }
    /// Everything that's on disk before anyone is asked: the sheet, what the house picks, and the most that each question can cost. It says whom to ask.
    fn deal(&mut self, card: Card, bytes: usize) -> Vec<(String, Line)> {
        let (day, at, games, mut ask) = (card.day.clone(), card.at, card.games.clone(), vec![]);
        // The person's own agents come for the sheet themselves, and hand in when they're ready.
        let l: Vec<(Player, bool)> = self.season.playing().filter(|p| p.kind != Kind::Agent).map(|p| (p.clone(), self.season.rich(&p.id, games.len()))).collect();
        for p in &mut self.season.players { if p.from.is_empty() { p.from = day.clone() } }
        self.season.rounds.push(Round { card, seal: String::new(), hands: vec![], results: vec![] });
        for (p, rich) in l {
            let line = self.lines.get(&p.id).cloned();
            let (came, note, picks) = if !rich { (Came::Broke, "Out of made-up money.".into(), vec![]) }
                else if p.kind != Kind::Model { (Came::In, String::new(), league::house(p.kind, &self.season.id, &day, &games)) }
                else if self.stopped.contains_key(&p.id) { (Came::Limit, "Not asked, because of its last bill.".into(), vec![]) }
                else if let Some(line) = line {
                    let most = line.most(bytes);
                    if self.hold(&day, &p.id, most) { ask.push((p.id, line)); continue }
                    (Came::Limit, format!("Not asked. It could cost {}, and that would pass your {} a day.", cost(most), cost(self.limit)), vec![])
                } else { (Came::Silent, "We don’t know whom to ask for it.".into(), vec![]) };
            if let Some(r) = self.season.rounds.last_mut() { r.card.answers.push(Answer { player: p.id, at, came, note, picks, spent: 0 }) }
        }
        ask
    }
    /// An answer is written down once, with what it cost. Whoever comes after the time is up has no picks.
    fn enter(&mut self, day: &str, id: &str, at: i64, said: Result<String, String>, bill: Bill) {
        let spent = self.paid(day, id, bill);
        let Some(r) = self.season.rounds.last_mut().filter(|r| r.seal.is_empty() && r.card.day == day && !r.card.answers.iter().any(|a| a.player == id)) else { return };
        let (came, note, picks) = match said {
            _ if at > r.card.until => (Came::Silent, Fault::Late.says(""), vec![]),
            Err(why) => (Came::Silent, why, vec![]),
            Ok(t) => match league::read(&t, &r.card.games) { Some(l) => (Came::In, String::new(), l), None => (Came::Muddled, "It answered, but not with picks we can read.".into(), vec![]) },
        };
        r.card.answers.push(Answer { player: id.into(), at, came, note, picks, spent });
    }
    /// Players come and go between sheets, so everyone who plays a day has the same one. `own`: one of the person's own can always come and go, because nobody asks it.
    fn still(&self, own: bool) -> Result<(), String> { if self.season.ended.is_some() { Err("This league is over. Start a new one first.".into()) } else if !own && self.open() { Err("They’re answering today’s sheet right now. Try again in a few minutes.".into()) } else { Ok(()) } }
    fn room(&self) -> Result<(), String> { if self.season.playing().count() >= SEATS { Err(format!("{SEATS} players is the most. Take one out first.")) } else { Ok(()) } }
    /// A name nobody has yet, and one to go in an address.
    fn free(&self, name: &str) -> (String, String) {
        let (l, name) = (&self.season.players, league::trim(name, 40));
        let name = std::iter::once(name.clone()).chain((2..).map(|i| format!("{name} ({i})"))).find(|n| !l.iter().any(|p| p.name.to_lowercase() == n.to_lowercase())).unwrap_or_default();
        let id = plain(&name, |x| l.iter().any(|p| p.id == x) || league::HOUSE.iter().any(|h| h.1 == x));
        (name, id)
    }
    /// One more. Whoever was here before comes back with the same results, so nobody gets rid of a bad week that way.
    fn join(&mut self, name: &str, kind: Kind, line: Option<Line>) -> Result<String, String> {
        self.still(false)?;
        self.room()?;
        let with = self.most() + line.as_ref().map_or(0, |l| l.most(TYPICAL));
        if with > self.limit && line.as_ref().is_some_and(|l| !l.free()) { return Err(format!("With it, one question to everyone could cost {}, and your limit is {} a day. Pick a cheaper one, or raise the limit first.", cost(with), cost(self.limit))) }
        let same = |p: &Player| p.kind == kind && (kind != Kind::Model || self.lines.get(&p.id).zip(line.as_ref()).is_some_and(|(a, b)| a.service == b.service && a.base == b.base && a.model == b.model));
        let id = match self.season.players.iter().position(same) {
            Some(i) if self.season.players[i].left.is_none() => return Err(format!("{} is in already.", self.season.players[i].name)),
            Some(i) => { self.season.players[i].left = None; self.season.players[i].id.clone() }
            None if kind != Kind::Model => { let p = league::seat(kind); let id = p.id.clone(); self.season.players.push(p); id }
            None => {
                let (name, id) = self.free(name);
                let (model, service) = line.as_ref().map_or(Default::default(), |x| (x.model.clone(), brains::service(&x.service).map_or("", |s| s.name).to_string()));
                self.season.players.push(Player { id: id.clone(), name, kind, model, service, from: String::new(), left: None });
                id
            }
        };
        self.stopped.remove(&id);
        if let Some(l) = line { self.lines.insert(id.clone(), l); }
        Ok(id)
    }
    /// Which player this agent is, if it was ever one.
    pub fn whose(&self, who: &Who) -> Option<&Player> { let id = self.agents.iter().find(|x| x.1 == who)?.0; self.season.players.iter().find(|p| p.id == *id) }
    /// One of the person's own comes in, or comes back. With a game left on today's sheet, today counts.
    fn enroll(&mut self, who: Who, name: &str, now: i64) -> Result<String, String> {
        self.still(true)?;
        let had = self.whose(&who).map(|p| (p.id.clone(), p.name.clone(), p.left.is_some()));
        if let Some((_, name, false)) = &had { return Err(format!("{name} is in already.")) }
        self.room()?;
        let id = match had {
            Some((id, ..)) => { for p in &mut self.season.players { if p.id == id { p.left = None } } id }
            None => {
                let (name, id) = self.free(name);
                let from = self.season.last().filter(|r| r.card.day == league::day(time::et(now).n) && r.shut() > now).map_or(String::new(), |r| r.card.day.clone());
                self.season.players.push(Player { id: id.clone(), name, kind: Kind::Agent, model: String::new(), service: String::new(), from, left: None });
                id
            }
        };
        self.season.ai_league = 2;
        self.agents.insert(id.clone(), who);
        Ok(id)
    }
    /// Out of the league from today on. Whoever played stays in the table, and whoever never did is gone.
    fn out(&mut self, id: &str, now: i64) {
        if self.season.rounds.iter().any(|r| r.answer(id).is_some()) { for p in &mut self.season.players { if p.id == id && p.left.is_none() { p.left = Some(league::day(time::et(now).n)) } } }
        else { self.season.players.retain(|p| p.id != id); self.lines.remove(id); self.agents.remove(id); }
        self.stopped.remove(id);
    }
    fn leave(&mut self, id: &str, now: i64) -> Result<String, String> {
        self.still(self.agents.contains_key(id))?;
        if self.season.on() && self.season.playing().count() <= 2 { return Err("A league needs two players. You can pause it, or end the season.".into()) }
        let name = self.season.playing().find(|p| p.id == id).ok_or("That player isn’t here anymore.")?.name.clone();
        self.out(id, now);
        Ok(name)
    }
    /// Its account under Your agents is gone, and a new one can get the same name. That one is somebody else, so nothing of this one is passed on.
    fn gone(&mut self, seat: &str, now: i64) {
        let Some(id) = self.whose(&Who::Seat(seat.into())).map(|p| p.id.clone()) else { return };
        if self.season.ended.is_none() { self.out(&id, now) }
        self.agents.remove(&id);
    }
    /// The same players again, from the first day. What today has cost still counts for today's limit.
    fn again(&self, today: &str) -> Desk {
        let mut d = Desk { limit: self.limit, days: self.days.iter().filter(|x| x.0 == today).map(|(d, p)| (d.clone(), p.clone())).collect(), keys: self.keys.clone(), lines: self.lines.clone(), agents: self.agents.clone(), seen: self.seen.clone(), ..Desk::default() };
        (d.season.time, d.season.sports) = (self.season.time, self.season.sports.clone());
        d.season.players = self.season.playing().filter(|p| p.kind != Kind::Agent || self.agents.contains_key(&p.id)).map(|p| Player { from: String::new(), ..p.clone() }).collect();
        if d.season.players.iter().any(|p| p.kind == Kind::Agent) { d.season.ai_league = 2 }
        d.lines.retain(|id, _| d.season.players.iter().any(|p| p.id == *id));
        d.agents.retain(|id, _| d.season.players.iter().any(|p| p.id == *id));
        d
    }
}
/// How long to wait before asking again how a game ended, in seconds, when it started so many hours ago.
fn pause(hours: i64) -> f64 { match hours { ..12 => 120.0, 12..72 => 1800.0, _ => 21_600.0 } }

/* ---------- the league that's open ---------- */
/// What isn't worth writing down. `tried`: the day we couldn't make a sheet, since when, and why. `away`: all the days like that. `rest`: the days before this one went by while it was paused. `met`: programs we wrote down since the app opened.
#[derive(Default)]
struct Live { met: usize, tried: Option<(i64, i64, &'static str)>, next: i64, away: BTreeSet<i64>, rest: i64, asked: HashMap<String, i64>, dice: HashMap<String, (String, Arc<Vec<f64>>)> }
#[derive(Default)]
pub struct League { desk: Mutex<Desk>, live: Mutex<Live>, lists: Cache<Vec<Model>>, wake: tokio::sync::Notify }
/// The league's own clock. In a rehearsal, a file in its folder can move it to another day.
pub fn now() -> i64 {
    let t = time::now();
    #[cfg(feature = "rehearsal")]
    let t = t + std::fs::read_to_string(place::folder().join("league-clock")).ok().and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0);
    t
}
fn ms(e: &App, secs: f64) -> i64 { e.m.secs(secs).as_millis() as i64 }
impl League {
    pub fn load(&self) -> Result<(), String> {
        let Some(d) = read::<Desk>(FILE)? else { return Ok(()) };
        if d.v > 1 || d.season.ai_league > 2 { return Err(format!("{}: {LATER}", place::folder().join(FILE).display())) }
        *lock(&self.desk) = d;
        Ok(())
    }
    /// Draw from it, without a copy.
    pub fn see<T>(&self, f: impl FnOnce(&Desk) -> T) -> T { f(&lock(&self.desk)) }
    /// On disk first. When that doesn't work, nothing changed.
    pub fn change<T>(&self, f: impl FnOnce(&mut Desk) -> Result<T, String>) -> Result<T, String> {
        let mut d = lock(&self.desk);
        let mut new = d.clone();
        let out = f(&mut new)?;
        if new != *d { tokio::task::block_in_place(|| write(FILE, &serde_json::to_vec(&new).unwrap_or_default())).map_err(|_| "We couldn’t write that to disk, so nothing changed.")?; *d = new }
        Ok(out)
    }
    /// A program introduced itself. The page offers the ones that did, so nobody has to type a name. It's only what they say, so there's a limit to how many are kept, and to how many new ones are written down each time the app is open.
    pub fn hello(&self, name: &str) {
        if self.see(|d| d.seen.iter().any(|x| x == name)) { return }
        { let mut l = lock(&self.live); if l.met >= 24 { return } l.met += 1 }
        let _ = self.change(|d| { d.seen.push(name.into()); if d.seen.len() > 12 { d.seen.remove(0); } Ok(()) });
    }
    pub fn gone(&self, seat: &str) { let _ = self.change(|d| { d.gone(seat, now()); Ok(()) }); }
    /// Why today's sheet isn't here yet, when there's something wrong.
    pub fn stuck(&self) -> Option<&'static str> { lock(&self.live).tried.filter(|t| t.0 == time::et(now()).n).map(|t| t.2) }
    /// How much of a player's results luck could explain. Chance only plays again when another bet ends.
    pub fn verdict(&self, season: &str, r: &Row, tries: usize) -> results::Verdict {
        let past = r.past();
        let key = format!("{season} {}", past.len());
        let dice = { let mut l = lock(&self.live); let x = l.dice.entry(r.who.id.clone()).or_default(); if x.0 != key { *x = (key, Arc::new(results::random(&past))) } x.1.clone() };
        results::verdict(&past, &dice, 0.0, tries)
    }
    /// The models a service has right now. Asked for again after ten minutes, and never before someone opens its page.
    pub async fn models(&self, service: &'static brains::Service) -> Result<Arc<Vec<Model>>, String> {
        let keyed = self.see(|d| d.keys.contains(service.id));
        self.lists.get(service.id, Duration::from_secs(600), || async move {
            let key = if keyed && !service.lists() { brains::key(service.id, &service.base()).await.map_err(|_| SHUT)? } else { None };
            brains::look(service.id, &service.base(), key.as_ref()).await.map_err(|f| f.says(service.name))
        }).await
    }
}
const SHUT: &str = "This computer’s password store didn’t open. If it’s locked, unlock it and try again.";

pub fn start(e: &App) { let e = e.clone(); tokio::spawn(async move { loop { turn(&e).await; tokio::select! { _ = tokio::time::sleep(e.m.secs(15.0)) => {}, _ = e.league.wake.notified() => {} } } }); }
/// One look at the clock: what was left undone, how games ended, and today's sheet when it's time. After the computer slept or the app was closed, this is what puts everything right.
async fn turn(e: &App) {
    let (l, t) = (&e.league, now());
    if l.see(|d| d.season.began.is_none()) { return }
    if l.see(Desk::open) { let _ = l.change(|d| { d.mend(t); Ok(()) }); }
    ends(e).await;
    let (t, n) = (now(), time::et(now()).n);
    // Never longer than that, because a clock that was ahead gets put back.
    if (0..=ms(e, AGAIN)).contains(&(lock(&l.live).next - t)) { return }
    let (due, behind) = l.see(|d| (!d.paused && d.season.due(t), d.season.behind(t)));
    let why = if due { round(e).await.err() } else if behind { catch_up(e).await.err() } else { return };
    let mut x = lock(&l.live);
    if due && why.is_some() { x.away.insert(n); }
    (x.next, x.tried) = match why { Some(why) => (t + ms(e, AGAIN), Some((n, x.tried.filter(|y| y.0 == n).map_or(t, |y| y.1), why))), None => (0, None) };
}
/// Days that went by without a sheet get their reason. Only for someone who knows what day it is: a clock that's a week ahead would write off a week.
fn write_off(l: &League, d: &mut Desk, t: i64) { let (paused, x) = (d.paused, lock(&l.live)); d.season.skip(t, |n| if paused || n < x.rest { "paused" } else if x.away.contains(&n) { "away" } else { "closed" }) }
/// Polymarket says what time it is with every answer. So this asks it for something first, before today's sheet is due.
async fn catch_up(e: &App) -> Result<(), &'static str> {
    let c = e.league.see(|d| d.season.sports.first().and_then(|s| cat(s))).ok_or("away")?;
    e.m.events(c).await.map_err(|_| "away")?;
    if e.m.off().abs() > 120_000 { return Err("clock") }
    e.league.change(|d| { write_off(&e.league, d, now()); Ok(()) }).map_err(|_| "disk")
}
/// How the games ended. A few questions at a time, because every account shares them.
async fn ends(e: &App) {
    let (l, t) = (&e.league, now());
    let open: Vec<(String, u32, String, i64)> = l.see(|d| d.season.rounds.iter().filter(|r| !r.seal.is_empty()).flat_map(|r| r.card.games.iter().filter(|g| t - g.start > ms(e, 5400.0) && !r.results.iter().any(|x| x.game == g.n)).map(|g| (r.card.day.clone(), g.n, g.market.clone(), g.start))).collect());
    let some: Vec<_> = { let mut x = lock(&l.live); open.into_iter().filter(|o| { let ready = x.asked.get(&o.2).is_none_or(|a| (t - a).abs() >= ms(e, pause((t - o.3) / 3_600_000))); if ready { x.asked.insert(o.2.clone(), t); } ready }).take(6).collect() };
    let id = l.see(|d| d.season.id.clone());
    for (day, n, slug, _) in some { if let Some(v) = e.m.settled(&slug).await {
        let _ = l.change(|d| { if d.season.id == id && let Some(r) = d.season.rounds.iter_mut().find(|r| r.card.day == day) && !r.results.iter().any(|x| x.game == n) { r.results.push(Result_ { game: n, pays: (v * 100.0).round() as u32, at: t }) } Ok(()) });
    } }
}
/// Today's games with the prices of this moment. None: Polymarket didn't give us what it takes. `all`: every sport has to be there.
async fn games(e: &App, sports: &[String], all: bool) -> Option<Vec<Game>> {
    let mut lists = vec![];
    for c in sports.iter().filter_map(|s| cat(s)) { match e.m.events(c).await { Ok(l) => lists.push(l.to_vec()), Err(_) if all => return None, Err(_) => {} } }
    if lists.is_empty() { return None }
    let l = league::choose(lists, now(), ms(e, LEAD));
    let mut set = tokio::task::JoinSet::new();
    for (i, ev) in l.iter().enumerate() { let (m, slug) = (e.m.clone(), ev.lines[0].slug.clone()); set.spawn(async move { (i, m.shown(&slug, 5.0).await.ok()) }); }
    let mut books = set.join_all().await;
    books.sort_by_key(|b| b.0);
    let out: Vec<Game> = l.iter().zip(books).filter_map(|(ev, (_, b))| { let b = b?; league::game(0, ev, Target::new(ev, &ev.lines[0], true).rate, &b.view(true), &b.view(false)) }).collect();
    (!out.is_empty() || l.is_empty()).then_some(out)
}
/// Today's round, from the sheet to the seal. Err: there's no sheet yet, and why.
async fn round(e: &App) -> Result<(), &'static str> {
    let (l, t) = (&e.league, now());
    let first = lock(&l.live).tried.filter(|x| x.0 == time::et(t).n).map_or(t, |x| x.1);
    let sports = l.see(|d| d.season.sports.clone());
    let mut games = games(e, &sports, t - first < 2 * ms(e, AGAIN)).await.ok_or("away")?;
    // With a wrong clock nobody can say which games have started.
    if e.m.off().abs() > 120_000 { return Err("clock") }
    let t2 = now();
    // The computer slept in the middle of it, and these prices aren't from one moment anymore.
    if time::et(t2).n != time::et(t).n || t2 - t > ms(e, LEAD) { return Err("away") }
    let day = league::day(time::et(t2).n);
    if games.is_empty() { return l.change(|d| { write_off(l, d, t2); d.season.missed.push(league::Missed { day, why: "none".into() }); Ok(()) }).map_err(|_| "disk") }
    renew(e).await;
    let t = now();
    let until = t + ms(e, WINDOW);
    // Prices take a while, and a game that starts before everyone's time is up isn't on the sheet.
    games.retain(|g| g.start > until);
    if games.is_empty() { return Err("away") }
    for (i, g) in games.iter_mut().enumerate() { g.n = i as u32 + 1 }
    let sheet = Arc::new(league::sheet(&day, &games));
    let card = Card { day: day.clone(), at: t, until, games, answers: vec![] };
    // Paused or ended while the prices were on their way.
    let Some(ask) = l.change(|d| Ok(if d.paused || !d.season.due(t) { None } else { write_off(l, d, t); Some(d.deal(card, sheet.len() + ASK.len())) })).map_err(|_| "disk")? else { return Ok(()) };
    // Whoever lives on this computer goes one after the other, and shares the time. Everyone else at once.
    let (near, far): (Vec<_>, Vec<_>) = ask.into_iter().partition(|x| x.1.near());
    let mut set = tokio::task::JoinSet::new();
    for (id, line) in far { let (e, sheet, day) = (e.clone(), sheet.clone(), day.clone()); set.spawn(async move { one(&e, &day, &id, &line, &sheet, until).await }); }
    { let (e, sheet, day) = (e.clone(), sheet.clone(), day.clone()); set.spawn(async move { let n = near.len() as i64; for (i, (id, line)) in near.into_iter().enumerate() { let t = now(); one(&e, &day, &id, &line, &sheet, t + (until - t) / (n - i as i64)).await } }); }
    while set.join_next().await.is_some() {}
    let _ = l.change(|d| { d.season.close(now(), &Fault::Late.says("")); Ok(()) });
    Ok(())
}
async fn one(e: &App, day: &str, id: &str, line: &Line, sheet: &str, until: i64) {
    let (said, bill) = question(e, day, id, line, sheet, until).await;
    let _ = e.league.change(|d| { d.enter(day, id, now(), said, bill); Ok(()) });
}
/// The question itself. There's a second one only when the service said no before it did anything, or when Claude says that its answer isn't in the form we asked for. Never a third.
async fn question(e: &App, day: &str, id: &str, l: &Line, sheet: &str, until: i64) -> (Result<String, String>, Bill) {
    let key = if l.keyed { match brains::key(&l.service, &l.at()).await { Ok(Some(k)) => Some(k), Ok(None) => return (Err(format!("There’s no key for {} on this computer.", brains::mid(l.who()))), Bill::Nothing), Err(_) => return (Err("This computer’s password store didn’t open.".into()), Bill::Nothing) } } else { None };
    // What an answer that was thrown away cost, in dollars.
    let mut first = 0.0;
    for last in [false, true] {
        let t = now();
        let Ok(left) = u64::try_from(until - t) else { break };
        let (r, bill) = brains::ask(l, key.as_ref(), sheet, Duration::from_millis(left)).await;
        if matches!(r, Err(Fault::Busy | Fault::Nobody)) && bill == Bill::Nothing && !last { tokio::time::sleep(e.m.secs(20.0)).await; continue }
        // Only with as much time left as this one took, or the second one would be paid for and come too late.
        if r == Err(Fault::Shape) && l.again() && !last && until - now() > now() - t {
            let most = l.most(sheet.len() + ASK.len());
            let had = match bill { Bill::Nothing => 0, Bill::Cost(c) => micro(c), Bill::Unsaid => most };
            if e.league.change(|d| Ok(d.hold_more(day, id, had, most))) == Ok(true) { first = had as f64 / 1e6; continue }
        }
        return (r.map_err(|f| f.says(l.who())), bill.and(first))
    }
    (Err(Fault::Late.says("")), Bill::Nothing.and(first))
}
/// What OpenRouter's models cost today. When it doesn't say, the old price stands, and the question itself forbids a higher one.
async fn renew(e: &App) {
    if !e.league.see(|d| d.asked().any(|l| l.service == "openrouter")) { return }
    let Some(s) = brains::service("openrouter") else { return };
    let Ok(l) = brains::look(s.id, &s.base(), None).await else { return };
    let _ = e.league.change(|d| { for x in d.lines.values_mut().filter(|x| x.service == "openrouter") { if let Some(m) = l.iter().find(|m| m.id == x.model) && let Some(p) = m.price { (x.price, x.each, x.json, x.brief) = (p, m.each, m.json, m.brief) } } Ok(()) });
}

/* ---------- buttons ---------- */
type St = State<App>;
fn go(to: &str) -> Out { Ok(Json(json!({ "go": to })).into_response()) }
async fn begin(State(e): St, _: Press) -> Out {
    e.league.change(|d| {
        if d.season.began.is_some() { return Err("This league has started already.".into()) }
        if d.season.playing().count() < 2 { return Err("A league needs two players at least.".into()) }
        d.season.began = Some(now());
        Ok(())
    })?;
    e.league.wake.notify_one();
    say("It’s on. Today’s sheet is being made.")
}
async fn house(State(e): St, _: Press, Path(id): Path<String>) -> Out {
    let h = league::HOUSE.iter().find(|h| h.1 == id).ok_or_else(|| no("We don’t have that player."))?;
    e.league.change(|d| d.join(h.2, h.0, None))?;
    say(format!("{} is in.", h.2))
}
/// One of the person's own: a program that said hello, or an agent with an account. From there on it's up to them: they ask it, and it hands in.
async fn agent(State(e): St, _: Press, Json(who): Json<Who>) -> Out {
    let name = match &who {
        Who::Program(n) => e.league.see(|d| d.seen.contains(n) || d.whose(&who).is_some()).then(|| n.clone()),
        Who::Seat(id) => lock(&e.players).find(id).map(|x| x.0.name),
    }.ok_or_else(|| no("That agent isn’t connected anymore."))?;
    let id = e.league.change(|d| d.enroll(who, &name, now()))?;
    go(&format!("/league/who/{id}"))
}
async fn leave(State(e): St, _: Press, Path(id): Path<String>) -> Out { say(format!("{} is out.", e.league.change(|d| d.leave(&id, now()))?)) }
#[derive(Deserialize)]
struct Key { service: String, key: Secret }
/// A key is one word. Anything else was copied wrong, and would go nowhere.
fn word(k: &Secret) -> Out<Secret> { let s = k.show().trim(); if s.is_empty() || s.len() > 500 || !s.bytes().all(|b| b.is_ascii_graphic()) { Err(no("That isn’t a whole key. Copy it again, all of it and nothing else.")) } else { Ok(Secret::new(s.into())) } }
/// Tried first with a question that costs nothing, and kept only when it works.
async fn key(State(e): St, _: Press, Json(b): Json<Key>) -> Out {
    let (s, k) = (brains::service(&b.service).filter(|s| !s.keys.is_empty()).ok_or_else(|| no("We don’t have that service."))?, word(&b.key)?);
    brains::look(s.id, &s.base(), Some(&k)).await.map_err(|f| no(&format!("{} The key wasn’t kept.", f.says(s.name))))?;
    brains::keep(s.id, &s.base(), &k).await.map_err(|_| no(SHUT))?;
    e.league.change(|d| { d.keys.insert(s.id.into()); Ok(()) })?;
    go(&format!("/league/add/{}", s.id))
}
#[derive(Deserialize)]
struct Which { of: String }
/// Out of the password store. Its players stay, and don't answer without one.
async fn unkey(State(e): St, _: Press, Json(b): Json<Which>) -> Out {
    let (s, base) = match brains::service(&b.of) { Some(s) => (s.id, s.base()), None => ("other", b.of.clone()) };
    if !e.league.see(|d| d.keys.contains(&b.of)) { return Err(no("There’s no key for that.")) }
    brains::forget(s, &base).await.map_err(|_| no(SHUT))?;
    e.league.change(|d| { d.keys.remove(&b.of); Ok(()) })?;
    say("The key is gone from this computer. If you don’t need it anywhere else, delete it at the service too.")
}
#[derive(Deserialize)]
struct New { service: String, model: String, #[serde(rename = "in")] i: Option<f64>, out: Option<f64> }
/// Two numbers off a price page, in dollars for a million tokens.
fn price(i: Option<f64>, o: Option<f64>) -> Out<(f64, f64)> { match (i, o) { (Some(i), Some(o)) if (0.0..=1000.0).contains(&i) && (0.0..=1000.0).contains(&o) => Ok((i, o)), _ => Err(no("Type both prices, in dollars for a million tokens. For free, write 0.")) } }
async fn model(State(e): St, _: Press, Json(b): Json<New>) -> Out {
    let s = brains::service(&b.service).filter(|s| s.id != "other").ok_or_else(|| no("We don’t have that service."))?;
    let keyed = !s.keys.is_empty();
    if keyed && !e.league.see(|d| d.keys.contains(s.id)) { return Err(no(&format!("Put your {} key in first.", s.name))) }
    let m = e.league.models(s).await?.iter().find(|m| m.id == b.model).cloned().ok_or_else(|| no(&format!("{} doesn’t have that model anymore.", s.name)))?;
    let price = if s.typed() { price(b.i, b.out)? } else { m.price.unwrap_or_default() };
    let line = Line { service: s.id.into(), base: String::new(), model: m.id, price, each: m.each, json: m.json, brief: m.brief, keyed };
    e.league.change(|d| d.join(&m.name, Kind::Model, Some(line)))?;
    go("/league#players")
}
#[derive(Deserialize)]
struct Other { at: String, key: Option<Secret>, model: Option<String>, name: String, #[serde(rename = "in")] i: Option<f64>, out: Option<f64> }
/// Someone's own script, or a service we don't know. It gets one made-up sheet first, so a mistake shows here and not in the middle of a day. A new key only stays when that works.
async fn other(State(e): St, _: Press, Json(b): Json<Other>) -> Out {
    let (at, name) = (brains::address(&b.at)?, league::trim(&b.name, 40));
    if name.is_empty() { return Err(no("Give it a name.")) }
    let model = league::trim(b.model.as_deref().unwrap_or(""), 200);
    let line = Line { service: "other".into(), base: at.clone(), model: if model.is_empty() { "player".into() } else { model }, price: price(b.i.or(Some(0.0)), b.out.or(Some(0.0)))?, each: 0.0, json: false, brief: false, keyed: b.key.is_some() };
    e.league.see(|d| d.clone().join(&name, Kind::Model, Some(line.clone())))?;
    let had = e.league.see(|d| d.keys.contains(&at));
    if let Some(k) = &b.key { brains::keep("other", &at, &word(k)?).await.map_err(|_| no(SHUT))?; e.league.change(|d| { d.keys.insert(at.clone()); Ok(()) })? }
    let r = match tryout(&e, &line).await { Ok(()) => e.league.change(|d| d.join(&name, Kind::Model, Some(line.clone()))).map(|_| ()), Err(why) => Err(why) };
    if r.is_err() && line.keyed && !had { let _ = brains::forget("other", &at).await; e.league.change(|d| { d.keys.remove(&at); Ok(()) })? }
    r?;
    go("/league#players")
}
/// Whoever is only slow gets in, because a real sheet leaves more time.
async fn tryout(e: &App, line: &Line) -> Result<(), String> {
    let (t, day, games) = (now(), league::day(time::et(now()).n), league::example());
    let sheet = league::sheet(&day, &games);
    let most = line.most(sheet.len() + ASK.len());
    if !e.league.change(|d| Ok(d.hold(&day, "tryout", most)))? { return Err(format!("Trying it could cost {}, and that would pass your limit for today.", cost(most))) }
    let (said, bill) = question(e, &day, "tryout", line, &sheet, t + 15_000).await;
    e.league.change(|d| { d.paid(&day, "tryout", bill); d.stopped.remove("tryout"); Ok(()) })?;
    match said {
        Err(why) if why != Fault::Late.says("") => Err(format!("We sent it a made-up sheet, and it didn’t work. {why} It isn’t in the league.")),
        Ok(t) if league::read(&t, &games).is_none() => Err("We sent it a made-up sheet, and it answered, but not with picks we can read. docs/LEAGUE.md shows what an answer looks like. It isn’t in the league.".into()),
        _ => Ok(()),
    }
}
#[derive(Deserialize)]
struct Limit { usd: f64 }
async fn limit(State(e): St, _: Press, Json(b): Json<Limit>) -> Out {
    if !(0.0..=100.0).contains(&b.usd) { return Err(no("Pick a limit from $0 to $100 a day.")) }
    let most = e.league.change(|d| { d.limit = micro(b.usd); Ok(d.most()) })?;
    say(if most > micro(b.usd) { format!("Saved. Together they can cost {} a day, so some of them will sit out.", cost(most)) } else { "Saved.".into() })
}
#[derive(Deserialize)]
struct When { time: u32 }
async fn when(State(e): St, _: Press, Json(b): Json<When>) -> Out {
    if !TIMES.contains(&b.time) { return Err(no("Pick one of the times on the list.")) }
    e.league.change(|d| { d.season.time = b.time; Ok(()) })?;
    say("Saved.")
}
async fn sport(State(e): St, _: Press, Path(id): Path<String>) -> Out {
    if !SPORTS.contains(&id.as_str()) { return Err(no("We don’t have that sport.")) }
    e.league.change(|d| { let l = &mut d.season.sports; if l.contains(&id) { if l.len() == 1 { return Err("It needs one sport at least.".into()) } l.retain(|x| *x != id) } else { l.push(id.clone()); l.sort_by_key(|x| SPORTS.iter().position(|y| y == x)) } Ok(()) })?;
    Ok(Json(json!({})).into_response())
}
async fn hold(State(e): St, _: Press) -> Out { e.league.change(|d| { d.paused = true; Ok(()) })?; say("Paused. No sheet is made and no AI is asked until you go on.") }
/// The days it was paused say so, even when midnight was a second ago.
async fn on(State(e): St, _: Press) -> Out { if e.league.change(|d| Ok(std::mem::replace(&mut d.paused, false)))? { lock(&e.league.live).rest = time::et(now()).n } e.league.wake.notify_one(); say("It goes on.") }
async fn once_more(State(e): St, _: Press, Path(id): Path<String>) -> Out { e.league.change(|d| d.stopped.remove(&id).map(|_| ()).ok_or("We didn’t stop asking that one.".into()))?; say("We ask it again from the next sheet on.") }
async fn end(State(e): St, _: Press) -> Out {
    e.league.change(|d| { if !d.season.on() { return Err("No league is running.".into()) } d.still(false)?; d.season.ended = Some(now()); Ok(()) })?;
    say("The season is over. Games that haven’t ended still count.")
}
/// The old season stays in the folder, in a file of its own.
async fn new(State(e): St, _: Press) -> Out {
    e.league.change(|d| {
        if d.season.ended.is_none() { return Err("End this season first.".into()) }
        tokio::task::block_in_place(|| write(&format!("league-{}.json", plain(&d.season.id, |_| false)), &serde_json::to_vec(&d.season).unwrap_or_default())).map_err(|_| "We couldn’t write that to disk, so nothing changed.")?;
        *d = d.again(&league::day(time::et(now()).n));
        Ok(())
    })?;
    go("/league")
}
pub fn routes() -> Router<App> {
    Router::new().route("/api/league/start", post(begin)).route("/api/league/house/{id}", post(house)).route("/api/league/agent", post(agent)).route("/api/league/leave/{id}", post(leave)).route("/api/league/key", post(key)).route("/api/league/unkey", post(unkey))
        .route("/api/league/model", post(model)).route("/api/league/other", post(other)).route("/api/league/limit", post(limit)).route("/api/league/when", post(when)).route("/api/league/sport/{id}", post(sport))
        .route("/api/league/pause", post(hold)).route("/api/league/on", post(on)).route("/api/league/again/{id}", post(once_more)).route("/api/league/end", post(end)).route("/api/league/new", post(new)).merge(crate::table::routes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use league::tests::on as game;
    fn line(model: &str, price: (f64, f64)) -> Line { Line { service: "openrouter".into(), base: String::new(), model: model.into(), price, each: 0.0, json: true, brief: true, keyed: true } }
    fn card(day: &str) -> Card { Card { day: day.into(), at: 100, until: 700, games: vec![game(1, "Hornets", "Magic", 4100, 6000), game(2, "Bulls", "Nets", 5500, 4600)], answers: vec![] } }
    fn desk() -> Desk { let mut d = Desk::default(); d.join("Dear", Kind::Model, Some(line("x/dear", (4.0, 20.0)))).unwrap(); d.join("Cheap", Kind::Model, Some(line("x/cheap", (0.1, 0.5)))).unwrap(); d.season.began = Some(0); d }
    const OK: &str = r#"{"picks":[{"game":1,"team":"Hornets","chance":50,"why":"Rested."}]}"#;
    fn came(d: &Desk, id: &str) -> Answer { d.season.rounds.last().unwrap().card.answers.iter().find(|a| a.player == id).unwrap().clone() }
    #[test]
    fn a_day_never_starts_what_could_pass_its_limit() {
        let mut d = desk();
        // Up to 18.88¢ for one and 0.472¢ for the other.
        assert_eq!((d.most(), cost(d.most())), (188_800 + 4_720, "20¢".into()));
        d.limit = 190_000;
        let ask = d.deal(card("2026-12-25"), TYPICAL);
        assert_eq!(ask.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["dear"]);
        assert!(came(&d, "cheap").came == Came::Limit && came(&d, "cheap").note.contains("19¢ a day") && d.days["2026-12-25"].all() == 188_800);
        // The real bill takes its place.
        d.enter("2026-12-25", "dear", 200, Ok(OK.into()), Bill::Cost(0.05));
        assert_eq!((d.days["2026-12-25"].clone(), came(&d, "dear").spent, came(&d, "dear").picks.len()), (Purse { spent: 50_000, held: BTreeMap::new() }, 50_000, 1));
        // The next one would fit now, and one that could cost more than what's left doesn't.
        assert!(d.hold("2026-12-25", "x", 140_000) && !d.hold("2026-12-25", "y", 1) && d.hold("2026-12-25", "free", 0) && d.hold("2026-12-26", "y", 190_000));
    }
    #[test]
    fn a_second_question_only_goes_out_when_the_day_has_room_for_it() {
        const DAY: &str = "2026-12-25";
        // One answer that cost 5¢ was thrown away, and another can cost 18.88¢.
        let after = |limit: u64, first: u64| { let mut d = Desk { limit, ..desk() }; d.deal(card(DAY), TYPICAL); let ok = d.hold_more(DAY, "dear", first, 188_800); (d, ok) };
        let (d, ok) = after(243_520, 50_000);
        assert!(ok && d.days[DAY].all() == 50_000 + 188_800 + 4_720);
        // A cent less, and it isn't asked. Everything stays the way it was.
        let (less, ok) = after(243_519, 50_000);
        assert!(!ok && less.days[DAY].all() == 188_800 + 4_720);
        // A first bill that was too high already ends the questions.
        assert!(!after(1_000_000, 188_801).1);
        // Both are on the bill, and together they aren't over the most.
        let mut both = d.clone();
        both.enter(DAY, "dear", 200, Ok(OK.into()), Bill::Cost(0.06).and(0.05));
        assert!(came(&both, "dear").spent == 110_000 && both.stopped.is_empty() && both.days[DAY].spent == 110_000);
        // Nobody knows what the second one cost, and the app stopped before anyone could say.
        let mut lost = d.clone();
        lost.enter(DAY, "dear", 200, Err("x".into()), Bill::Unsaid.and(0.05));
        let mut crash = d;
        crash.mend(900);
        assert!(came(&lost, "dear").spent == 238_800 && came(&crash, "dear").spent == 238_800 && league::check(&crash.season) == Ok(()));
        // Free is free, and leaves no trace. One that sent a bill all the same isn't.
        let mut free = Desk::default();
        assert!(free.hold_more(DAY, "x", 0, 0) && free.days.is_empty() && !free.hold_more(DAY, "x", 5, 0));
        // What the page promises has the second question in it, and never more than the limit.
        let mut d = Desk::default();
        d.join("Claude", Kind::Model, Some(Line { service: "anthropic".into(), ..line("claude-x", (4.0, 20.0)) })).unwrap();
        assert_eq!((d.most(), d.worst(), Desk { limit: 300_000, ..d.clone() }.worst()), (188_800, 377_600, 300_000));
    }
    #[test]
    fn a_bill_nobody_knows_counts_as_the_most_and_one_over_it_ends_the_questions() {
        let mut d = desk();
        d.deal(card("2026-12-25"), TYPICAL);
        d.enter("2026-12-25", "dear", 200, Err("It didn’t answer in time.".into()), Bill::Unsaid);
        assert_eq!((came(&d, "dear").came, came(&d, "dear").spent), (Came::Silent, 188_800));
        d.enter("2026-12-25", "cheap", 200, Ok(OK.into()), Bill::Cost(3.0));
        // Its picks stand, because it made them. The next sheet it doesn't get.
        assert!(came(&d, "cheap").came == Came::In && d.stopped["cheap"].starts_with("One answer cost $3, and at its price it couldn’t be more than 0.5¢.") && d.most() == 188_800);
        d.season.close(300, "");
        assert!(d.deal(card("2026-12-26"), TYPICAL).iter().all(|x| x.0 != "cheap") && came(&d, "cheap").came == Came::Limit);
    }
    #[test]
    fn whoever_comes_late_or_talks_nonsense_has_no_picks() {
        let mut d = desk();
        d.deal(card("2026-12-25"), TYPICAL);
        d.enter("2026-12-25", "dear", 701, Ok(OK.into()), Bill::Cost(0.01));
        d.enter("2026-12-25", "cheap", 300, Ok("I would rather talk about the weather.".into()), Bill::Cost(0.001));
        assert!(came(&d, "dear").came == Came::Silent && came(&d, "dear").picks.is_empty() && came(&d, "cheap").came == Came::Muddled);
        // Once it's written, a second answer changes nothing.
        d.enter("2026-12-25", "cheap", 301, Ok(OK.into()), Bill::Nothing);
        assert!(came(&d, "cheap").came == Came::Muddled);
        d.season.close(700, "");
        d.enter("2026-12-25", "cheap", 301, Ok(OK.into()), Bill::Nothing);
        assert_eq!(league::check(&d.season), Ok(()));
    }
    #[test]
    fn after_a_crash_nobody_is_asked_twice() {
        let mut d = desk();
        d.deal(card("2026-12-25"), TYPICAL);
        d.enter("2026-12-25", "cheap", 200, Ok(OK.into()), Bill::Cost(0.001));
        // What's on disk is all there is after a crash.
        let mut d: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert!(d.open());
        d.mend(900);
        assert!(!d.open() && came(&d, "dear").came == Came::Silent && came(&d, "dear").spent == 188_800 && came(&d, "cheap").came == Came::In && d.days["2026-12-25"] == Purse { spent: 188_800 + 1_000, held: BTreeMap::new() });
        assert_eq!(league::check(&d.season), Ok(()));
    }
    #[test]
    fn players_come_and_go_and_keep_their_results() {
        let mut d = desk();
        assert!(d.join("Dear", Kind::Model, Some(line("x/dear", (4.0, 20.0)))).unwrap_err().contains("in already") && d.join("", Kind::Coin, None).is_err());
        // The same name for another model, and a name that would be somebody else's address.
        assert_eq!((d.join("Dear", Kind::Model, Some(line("y/dear", (0.0, 0.0)))).unwrap(), d.join("Coin", Kind::Model, Some(line("z/coin", (0.0, 0.0)))).unwrap()), ("dear-2".into(), "coin-2".into()));
        assert_eq!(d.season.players.iter().find(|p| p.id == "dear-2").unwrap().name, "Dear (2)");
        // Never played: gone. Played: it stays in the file, and comes back as the same one.
        assert!(d.leave("dear-2", 0).is_ok() && !d.season.players.iter().any(|p| p.id == "dear-2"));
        d.deal(card("2026-12-25"), TYPICAL);
        assert!(d.leave("dear", 0).unwrap_err().contains("right now") && d.join("", Kind::Coin, None).is_err());
        d.season.close(700, "");
        d.leave("dear", 0).unwrap();
        assert!(d.season.players.iter().any(|p| p.id == "dear" && p.left.is_some()) && d.most() == 4_720);
        assert_eq!((d.join("Dear", Kind::Model, Some(line("x/dear", (4.0, 20.0)))).unwrap(), d.season.players.iter().filter(|p| p.id == "dear").count()), ("dear".into(), 1));
        // Too dear for the limit, and too many.
        assert!(d.join("Gold", Kind::Model, Some(line("x/gold", (100.0, 500.0)))).unwrap_err().contains("your limit is $1"));
        for i in 0..4 { d.join(&format!("F{i}"), Kind::Model, Some(line(&format!("f/{i}"), (0.0, 0.0)))).unwrap(); }
        assert!(d.season.playing().count() == SEATS && d.join("F9", Kind::Model, Some(line("f/9", (0.0, 0.0)))).unwrap_err().contains("the most"));
        d.days = BTreeMap::from([("2026-12-24".into(), Purse { spent: 5, ..Purse::default() }), ("2026-12-25".into(), Purse { spent: 7, ..Purse::default() })]);
        let n = d.again("2026-12-25");
        assert!(n.spent() == 7 && n.season.playing().count() == SEATS && n.season.began.is_none() && n.season.id != d.season.id && n.lines.len() == 7 && n.season.players.iter().all(|p| p.from.is_empty()));
    }
    /// The day it is at 100 on the clock.
    const TODAY: &str = "1969-12-31";
    fn claude() -> Who { Who::Program("Claude Code".into()) }
    fn hand(d: &mut Desk, id: &str) { d.season.take(Answer { player: id.into(), ..league::tests::handed(200) }) }
    #[test]
    fn a_file_from_before_opens_and_stays_the_way_it_was() {
        let old = include_str!("../tests/old-folder/league.json");
        let mut d: Desk = serde_json::from_str(old).unwrap();
        assert!(serde_json::to_string(&d).unwrap() == old.trim_end() && d.whose(&claude()).is_none());
        // Only an agent makes it the newer version, and every day from before is still what it was.
        let days = d.season.rounds.clone();
        d.enroll(claude(), "Claude Code", 1_800_000_000_000).unwrap();
        assert!(d.season.ai_league == 2 && d.season.rounds == days && league::check(&d.season) == Ok(()));
    }
    #[test]
    fn the_persons_own_can_come_while_a_sheet_is_out() {
        let mut d = desk();
        d.deal(card(TODAY), TYPICAL);
        // The others are still thinking, so no model comes in. Nobody asks an agent, so it can, and today counts for it.
        assert!(d.join("Late", Kind::Model, Some(line("x/late", (0.0, 0.0)))).unwrap_err().contains("right now"));
        assert_eq!((d.enroll(claude(), "Claude Code", 100), d.enroll(claude(), "Claude Code", 100)), (Ok("claude-code".into()), Err("Claude Code is in already.".into())));
        assert!(d.whose(&claude()).unwrap().from == TODAY && d.season.missing(d.season.last().unwrap()).len() == 1);
        hand(&mut d, "claude-code");
        d.season.close(700, "");
        let r = d.season.last().unwrap();
        assert!(r.own("claude-code") == Some(200) && r.card.answers.len() == 5 && league::check(&d.season) == Ok(()));
        // On the next sheet it isn't asked either, and nobody writes down that it said nothing.
        assert!(d.deal(card("1970-01-01"), TYPICAL).iter().all(|x| x.0 != "claude-code"));
        d.season.close(700, "");
        assert!(d.season.last().unwrap().answer("claude-code").is_none() && league::check(&d.season) == Ok(()));
        // The last game has started: it plays from the next sheet on.
        let mut d = desk();
        d.deal(card(TODAY), TYPICAL);
        d.season.close(700, "");
        d.enroll(claude(), "Claude Code", 1_000_000).unwrap();
        assert_eq!(d.whose(&claude()).unwrap().from, "");
        d.deal(card("1970-01-01"), TYPICAL);
        assert_eq!(d.whose(&claude()).unwrap().from, "1970-01-01");
    }
    #[test]
    fn an_agent_that_comes_back_is_the_same_player() {
        let mut d = desk();
        d.enroll(claude(), "Claude Code", 100).unwrap();
        // It never played, so there's no trace of it.
        d.leave("claude-code", 100).unwrap();
        assert!(d.whose(&claude()).is_none() && d.agents.is_empty() && d.season.players.len() == 5);
        d.enroll(claude(), "Claude Code", 100).unwrap();
        d.deal(card(TODAY), TYPICAL);
        hand(&mut d, "claude-code");
        // Out while the others are still thinking, and back the same day: with the same picks, and no second try.
        d.leave("claude-code", 100).unwrap();
        assert!(d.whose(&claude()).unwrap().left.as_deref() == Some(TODAY) && d.leave("claude-code", 100).is_err());
        assert_eq!(d.enroll(claude(), "Claude Code", 100), Ok("claude-code".into()));
        assert!(d.season.last().unwrap().answer("claude-code").is_some() && d.season.players.len() == 6);
        // One with an account and the same name is somebody else.
        let seat = Who::Seat("claude-code".into());
        assert_eq!((d.enroll(seat.clone(), "Claude Code", 100), d.whose(&seat).unwrap().name.as_str()), (Ok("claude-code-2".into()), "Claude Code (2)"));
        // Its account is removed, and the next one with that name is a new player.
        hand(&mut d, "claude-code-2");
        d.gone("claude-code", 100);
        assert!(d.whose(&seat).is_none() && d.season.players.iter().any(|p| p.id == "claude-code-2" && p.left.is_some()) && d.whose(&claude()).unwrap().left.is_none());
        assert_eq!(d.enroll(seat, "Claude Code", 100), Ok("claude-code-3".into()));
        d.gone("nobody", 100);
        d.season.close(700, "");
        assert_eq!(league::check(&d.season), Ok(()));
        // Ten is the most for them too, also for one that comes back.
        d.leave("claude-code", 100).unwrap();
        for i in 0..4 { d.enroll(Who::Program(format!("A{i}")), &format!("A{i}"), 100).unwrap(); }
        assert!(d.season.playing().count() == SEATS && d.enroll(claude(), "Claude Code", 100).unwrap_err().contains("the most"));
        // And two is the least.
        while d.season.playing().count() > 2 { let id = d.season.playing().last().unwrap().id.clone(); d.leave(&id, 100).unwrap(); }
        assert!(d.leave("home", 100).unwrap_err().contains("needs two players"));
    }
    #[test]
    fn a_new_season_keeps_the_persons_agents() {
        let mut d = desk();
        d.enroll(claude(), "Claude Code", 100).unwrap();
        d.enroll(Who::Seat("scout".into()), "Scout", 100).unwrap();
        d.seen = vec!["Claude Code".into(), "Codex".into()];
        d.deal(card(TODAY), TYPICAL);
        for id in ["claude-code", "scout"] { hand(&mut d, id) }
        d.season.close(700, "");
        let one = d.clone();
        // This account goes when the season is over already. Its results stay, and nobody can hand in for it anymore.
        d.season.ended = Some(800);
        d.gone("scout", 900);
        assert!(d.season.players.iter().any(|p| p.id == "scout" && p.left.is_none()) && d.agents.len() == 1);
        let n = d.again(TODAY);
        assert!(n.season.ai_league == 2 && n.whose(&claude()).is_some_and(|p| p.from.is_empty()) && !n.season.players.iter().any(|p| p.id == "scout") && n.agents.len() == 1 && n.seen == d.seen);
        // Without any of them it's the version that everyone can read.
        let mut d = one;
        for id in ["claude-code", "scout"] { d.leave(id, 800).unwrap(); }
        d.season.ended = Some(900);
        let n = d.again(TODAY);
        assert!(n.season.ai_league == 1 && n.agents.is_empty() && league::check(&d.season) == Ok(()));
    }
    #[test]
    fn small_money_reads_well() {
        assert_eq!([cost(0), cost(400), cost(11_500), cost(99_000), cost(99_001), cost(188_800), cost(1_000_000), cost(1_204_001)], ["nothing", "under 0.1¢", "1.2¢", "9.9¢", "10¢", "19¢", "$1", "$1.21"].map(String::from));
        assert_eq!((pause(3), pause(13), pause(100)), (120.0, 1800.0, 21_600.0));
    }
}
