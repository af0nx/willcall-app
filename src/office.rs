//! Your account on this computer: the only file that sends orders.
//! Everything that costs real money starts with a button on our own page and a yes from your passkey for that exact order. Agents have no way around it.
//! With practice money the same road leads to the practice account instead, nobody asks for a passkey, and agents may bet.
use crate::{exchange::*, house::House, makers::{self, Choice, Says}, market::{EPS, Event, Line, Market, View, lock}, orders::*, passkey::{self, Made, Passkey, mark, secret}, place, players::Players, polymarket::Us, practice::{Practice, START}, start::Beat, states, time, vault::{self, Secret}};
use axum::{Json, Router, extract::{FromRequestParts, Path, State}, http::{HeaderMap, StatusCode, header, request::Parts}, response::{IntoResponse, Response}, routing::post};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::HashMap, io::Write, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicI64, Ordering::Relaxed}}, time::Instant};

pub struct Fail(pub StatusCode, pub String);
impl IntoResponse for Fail { fn into_response(self) -> Response { (self.0, Json(json!({ "error": self.1 }))).into_response() } }
impl From<String> for Fail { fn from(s: String) -> Self { Fail(StatusCode::BAD_REQUEST, s) } }
pub type Out<T = Response> = Result<T, Fail>;
pub fn no(why: &str) -> Fail { Fail(StatusCode::BAD_REQUEST, why.into()) }
fn away() -> Fail { Fail(StatusCode::BAD_GATEWAY, "We can’t reach Polymarket’s prices right now, so nothing was sent. Try again in a moment.".into()) }
/// For whoever looks at the log. Never a key.
fn note(what: impl std::fmt::Display) { eprintln!("{}: {what}", time::clock(time::now())) }

/* ---------- files ---------- */
/// Written to a new file first, and only this person can read it. A crash never leaves half a file.
pub fn write(name: &str, b: &[u8]) -> std::io::Result<()> {
    let dir = place::folder();
    let (tmp, end) = (dir.join(format!("{name}.tmp")), dir.join(name));
    // One left behind could be a link to somewhere else, or a file that others can read.
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    let mut f = o.open(&tmp)?;
    f.write_all(b)?;
    f.sync_all()?;
    std::fs::rename(&tmp, &end)?;
    // Windows can't open a folder like a file, and doesn't need this.
    #[cfg(unix)]
    std::fs::File::open(end.parent().unwrap_or(&dir))?.sync_all()?;
    Ok(())
}
/// None: there's no such file yet. A file that can't be read is never replaced, because it may be someone's account.
pub fn read<T: serde::de::DeserializeOwned>(name: &str) -> Result<Option<T>, String> {
    let p: PathBuf = place::folder().join(name);
    match std::fs::read(&p) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None), Err(e) => Err(format!("{}: {e}", p.display())), Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|e| format!("{}: {e}", p.display())) }
}

pub const LATER: &str = "a newer Willcall wrote this file, and this one would lose part of it. Open the newer one.";

/// Who may open the page, and with which passkeys.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Doors { #[serde(default)] pub passkeys: Vec<Passkey>, /* fingerprints of the browsers that were let in */ #[serde(default)] pub open: Vec<String> }
/// How programs on this computer talk to the running copy: one secret to open the page, another for agents.
#[derive(Serialize, Deserialize, Clone)]
pub struct Local { pub launch: String, pub agent: String }

/* ---------- the office ---------- */
/// A confirmation: one order, one minute, one use.
#[derive(Clone)]
pub struct Deal { pub order: Order, pub until: i64, pub used: bool, /* why it wasn't sent after all */ pub why: Option<String>, /* the idea it came from */ from: Option<String> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Buy { how: How, usd: f64, price: Option<f64> }, Sell }
/// Something an agent suggested. It's only words until the customer opens it.
#[derive(Clone, Debug)]
pub struct Idea { pub id: String, pub at: i64, pub by: String, pub cat: String, pub event: String, pub slug: String, pub long: bool, pub title: String, pub pick: String, pub what: What, pub why: String }
const HOUR: i64 = 3_600_000;

pub struct Office {
    pub m: Market, acc: Mutex<Real>, /* one conversation with the exchange at a time */ run: tokio::sync::Mutex<()>, /* what's on disk */ disk: Mutex<Vec<u8>>, /* the last change couldn't be written */ owed: AtomicBool, /* when someone last had the page open */ eyes: AtomicI64,
    /// The practice account. When it's here there is no other: no key is read, and nothing is sent to the exchange.
    practice: Option<Arc<House>>, pub maker: Arc<Mutex<Choice>>,
    /// Empty for the person's own account. An agent with an account of its own has an office of its own: its name, its folder, and no way to the others.
    pub name: String, folder: String, /* removed: nothing more is done or written */ gone: AtomicBool, /* the others, which only the person's own office has */ pub players: Mutex<Players>, /* real bets the person wrote down, only here too */ pub notes: crate::notebook::Notes, pub alerts: crate::alerts::Alerts, /* one for everyone, because the person's agents play in it too */ pub league: Arc<crate::season::League>,
    /// The last agent that introduced itself here. Only a label: it's what the agent says, not something we checked.
    pub who: Mutex<String>, /* this minute, and questions in it */ asks: Mutex<(i64, u32)>, /* what chance would have paid, for so many finished bets */ pub dice: Mutex<((usize, i64), Arc<(Vec<f64>, Beat)>)>,
    /// The key, once it's out of the password store, for as long as the app is open.
    us: tokio::sync::Mutex<Option<Arc<House>>>,
    deals: Mutex<HashMap<String, Deal>>, ideas: Mutex<Vec<Idea>>, pub doors: Mutex<Doors>, pub local: Mutex<Local>, /* one-time ways in, until when, and who came in with each */ tickets: Mutex<HashMap<String, (i64, Option<String>)>>, /* what the next program that wants a way in has to sign */ pub word: Mutex<String>, /* questions of an agent that are being answered */ pub turns: tokio::sync::Semaphore, pub bye: tokio::sync::Notify,
}
pub type App = Arc<Office>;
type St = State<App>;
const KEY: &str = "Polymarket US key";

impl Office {
    pub fn open() -> Result<App, String> {
        std::fs::create_dir_all(place::folder()).map_err(|e| format!("{}: {e}", place::folder().display()))?;
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(place::folder(), std::fs::Permissions::from_mode(0o700)); }
        let local = match read("local.json")? { Some(l) => l, None => { let l = Local { launch: secret(), agent: secret() }; write("local.json", &serde_json::to_vec(&l).unwrap()).map_err(|e| e.to_string())?; l } };
        let m = Market::new();
        let maker = Arc::new(Mutex::new(read("maker.json")?.unwrap_or_default()));
        let e = Office::desk(m, place::practice(), local, maker, Default::default(), "", "")?;
        *lock(&e.doors) = read("doors.json")?.unwrap_or_default();
        // With a real account there are no others.
        if e.practice.is_some() { *lock(&e.players) = Players::open(&e)?; e.notes.load()?; e.alerts.load()?; e.league.load()? }
        Ok(e)
    }
    /// One account: the person's own, or an agent's. They share prices, the maker and the league, and nothing else.
    fn desk(m: Market, play: bool, local: Local, maker: Arc<Mutex<Choice>>, league: Arc<crate::season::League>, name: &str, folder: &str) -> Result<App, String> {
        let practice = if play { Some(Arc::new(House::Practice(Practice::open(m.clone(), folder)?))) } else { None };
        let c = Clock { now: time::now(), pace: m.pace };
        let mut acc = read(&format!("{folder}{}", file(play)))?.unwrap_or_else(|| if play { Real::practice(START, c) } else { Real::new(String::new()) });
        // Written by a later version, with things in it that we'd throw away.
        if acc.history.v > 1 { return Err(format!("{}: {LATER}", place::folder().join(format!("{folder}{}", file(play))).display())) }
        // The file doesn't get to say which money it is.
        acc.practice = play;
        if play { acc.mend(START, c) }
        acc.moved(None, c);
        Ok(Arc::new(Office { m, acc: Mutex::new(acc), run: Default::default(), disk: Mutex::default(), owed: AtomicBool::new(false), eyes: AtomicI64::new(0), practice, maker, name: name.into(), folder: folder.into(), gone: AtomicBool::new(false), players: Mutex::default(), notes: Default::default(), alerts: Default::default(), league, who: Mutex::new("An agent".into()), asks: Mutex::default(), dice: Mutex::default(), us: Default::default(), deals: Mutex::default(), ideas: Mutex::default(), doors: Mutex::default(), local: Mutex::new(local), tickets: Mutex::default(), word: Mutex::new(secret()), turns: tokio::sync::Semaphore::new(4), bye: Default::default() }))
    }
    /// An account with practice money for one agent. It's never anything else, whatever the person's own is.
    pub fn seat(&self, name: &str, folder: &str, key: String) -> Result<App, String> { Office::desk(self.m.clone(), true, Local { launch: secret(), agent: key }, self.maker.clone(), self.league.clone(), name, folder) }
    /// The id of the agent this account belongs to. None: it's the person's own.
    pub fn agent(&self) -> Option<&str> { self.folder.strip_prefix("agents/")?.strip_suffix('/') }
    /// Whose secret is this? The answer is the only account an agent ever gets to.
    pub fn whose(self: &App, key: &str) -> Option<App> {
        let is = |e: &App| aws_lc_rs::constant_time::verify_slices_are_equal(key.as_bytes(), lock(&e.local).agent.as_bytes()).is_ok();
        if is(self) { return Some(self.clone()) }
        lock(&self.players).seats.iter().map(|x| &x.1).find(|e| is(e)).cloned()
    }
    /// So many questions in a minute, for each account.
    pub fn calm(&self, most: u32) -> bool {
        let (mut x, minute) = (lock(&self.asks), time::now() / 60_000);
        if x.0 != minute { *x = (minute, 0) }
        x.1 += 1;
        x.1 <= most
    }
    fn clock(&self) -> Clock { Clock { now: time::now(), pace: self.m.pace } }
    fn watched(&self, c: Clock) -> bool { !c.past(self.eyes.load(Relaxed), 15.0) }
    /// Safely on disk before anything else happens. False when it couldn't be.
    fn save(&self) -> bool {
        if self.gone.load(Relaxed) { return true }
        let mut disk = lock(&self.disk);
        let Ok(b) = serde_json::to_vec(&*lock(&self.acc)) else { return false };
        if *disk == b { return true }
        let done = tokio::task::block_in_place(|| write(&format!("{}{}", self.folder, file(self.practice.is_some())), &b));
        self.owed.store(done.is_err(), Relaxed);
        match done { Ok(()) => *disk = b, Err(x) => { note(format!("the account could not be saved: {x}")); return false } }
        true
    }
    /// The last change isn't on disk, and nothing new is sent until it is.
    pub fn stuck(&self) -> bool { self.owed.load(Relaxed) }
    fn keep_doors(&self, d: &Doors) -> Out<()> { write("doors.json", &serde_json::to_vec(d).unwrap_or_default()).map_err(|_| Fail(StatusCode::INTERNAL_SERVER_ERROR, "We couldn’t write that to disk, so nothing changed.".into())) }
    /// A copy to draw from.
    pub fn see(&self) -> Real { lock(&self.acc).clone() }
    /// Same, and someone is looking, so keep it fresh.
    pub fn watch(&self) -> Real { self.eyes.store(time::now(), Relaxed); self.see() }
    pub fn deal(&self, t: &str) -> Option<Deal> { lock(&self.deals).get(t).cloned() }
    /// An order's place in the line: shares before it now, and when it got there.
    pub fn queue(&self, o: &Order) -> Option<(f64, f64)> { self.practice.as_ref()?.ahead(&o.part.as_ref()?.id) }

    /* ---------- the way in ---------- */
    pub fn ticket(&self) -> String { let (t, now) = (secret(), time::now()); let mut l = lock(&self.tickets); l.retain(|_, x| x.0 > now); l.insert(t.clone(), (now + 120_000, None)); t }
    /// Let this browser in, once, and give it a secret of its own. Some(None): it was in already.
    /// The way in was on a command line, where others on this computer can read it. If two come with the same one we can't say who's the thief, so nobody stays in.
    pub fn admit(&self, t: &str, h: &HeaderMap) -> Option<Option<String>> {
        let (now, me, mut l) = (time::now(), self.who(h), lock(&self.tickets));
        // After the clock went back, one from before could be good for hours.
        let first = l.get(t).filter(|x| x.0 > now && x.0 <= now + 120_000)?.1.clone();
        let mut d = lock(&self.doors);
        if let Some(first) = first {
            if me.as_ref() == Some(&first) { return Some(None) }
            l.remove(t);
            d.open.retain(|x| *x != first);
            let _ = self.keep_doors(&d);
            return me.map(|_| None)
        }
        if me.is_some() { l.remove(t); return Some(None) }
        let s = secret();
        l.insert(t.into(), (now + 120_000, Some(mark(&s))));
        if d.open.len() >= 10 { d.open.remove(0); }
        d.open.push(mark(&s));
        let _ = self.keep_doors(&d);
        Some(Some(s))
    }
    pub fn known(&self, h: &HeaderMap) -> bool { self.who(h).is_some() }
    /// The fingerprint of this browser, if it was let in.
    fn who(&self, h: &HeaderMap) -> Option<String> {
        let s = h.get_all(header::COOKIE).iter().filter_map(|c| c.to_str().ok()).flat_map(|c| c.split(';')).find_map(|c| c.trim().strip_prefix("willcall="));
        s.map(mark).filter(|m| lock(&self.doors).open.contains(m))
    }

    /* ---------- what agents can do ---------- */
    pub fn ideas(&self) -> Vec<Idea> { let now = time::now(); let mut l = lock(&self.ideas); l.retain(|i| now - i.at < HOUR); l.clone() }
    /// Write an idea on the customer's page. Nothing is priced, held or sent.
    pub fn suggest(&self, i: Idea) -> Result<(), String> {
        let n = self.ideas().len();
        if n >= 10 { return Err("There are already 10 ideas waiting for the customer. They have to look at those first.".into()) }
        lock(&self.ideas).insert(0, i);
        Ok(())
    }
    /// Taking things back never costs money, so agents may do it too.
    pub fn take_out(self: &App, id: &str, why: &str) -> bool {
        if !lock(&self.acc).leave(id, why, self.clock()) { return false }
        self.after();
        self.pull();
        true
    }
    pub fn halt(self: &App, why: &str) -> usize {
        let n = lock(&self.acc).stop(why, self.clock());
        note(format!("stop, with {n} in line"));
        self.after();
        self.pull();
        n
    }

    /* ---------- talking to the exchange ---------- */
    /// Their line to the exchange. Key: there's no key. Later: the password store didn't answer, and nothing is wrong with the key.
    async fn house(&self) -> Said<Arc<House>> {
        if let Some(p) = &self.practice { return Ok(p.clone()) }
        if !place::OPEN { return Err(Oops::Key) }
        let mut us = self.us.lock().await;
        if let Some(u) = &*us { return Ok(u.clone()) }
        let s = vault::get(KEY).await.map_err(|e| { note(format!("the password store didn’t answer: {e}")); Oops::Later })?.ok_or(Oops::Key)?;
        let u = s.show().split_once('\n').and_then(|(id, x)| Us::with(id, &Secret::new(x.into()))).ok_or(Oops::Key)?;
        Ok(us.insert(Arc::new(House::Real(u))).clone())
    }
    /// Everything there is to do right now, in order. Only for whoever holds `run`.
    async fn work(self: &App) {
        if self.gone.load(Relaxed) || lock(&self.acc).key.is_empty() { return }
        match self.house().await {
            Ok(h) => for _ in 0..50 {
                let c = self.clock();
                let todo = lock(&self.acc).next(c, self.watched(c));
                let Some(t) = todo else { break };
                self.step(&h, t).await;
            },
            Err(x) => lock(&self.acc).unseen(x, self.clock()),
        }
        let done = lock(&self.acc).forget(self.clock());
        if done { self.forget().await }
        self.after();
    }
    async fn forget(&self) { *self.us.lock().await = None; match vault::drop(KEY).await { Ok(()) => note("key deleted"), Err(e) => { note(format!("the key could not be deleted from the password store: {e}")); lock(&self.acc).warn("We couldn’t delete your key from this computer’s password store. Look for “Willcall” there and delete it yourself.", self.clock()) } } }
    fn after(&self) { self.save(); for t in std::mem::take(&mut lock(&self.acc).news) { note(t) } }
    async fn step(self: &App, h: &House, t: Todo) {
        let a = || lock(&self.acc);
        match t {
            Todo::Place(o, x) => {
                // The first time, put it on the market's own steps. Sent again, it has to be the very same.
                let x = if x.key.is_empty() { match h.fit(&x).await { Ok(x) => x, Err(why) => { a().answered(&o, Err(why), self.clock()); return self.after() } } } else { x };
                let ready = a().sending(&o, x, self.clock());
                let Some(x) = ready else { return self.after() };
                let rate = a().active().find(|y| y.id == o).map_or(FEE, |y| y.to.rate);
                if !self.save() { a().unsent(&o, self.clock()); return self.after() }
                note(format!("sending {}: {} {} of {} {} at {}, {:?}", x.key, if x.buy { "buy" } else { "sell" }, x.shares, x.slug, if x.long { "long" } else { "short" }, x.price, x.life));
                let r = h.place(&x, rate).await;
                note(format!("{} got {r:?}", x.key));
                a().answered(&o, r, self.clock());
            }
            Todo::Look(o, there, x) => { let r = h.look(&there, &x).await; a().looked(&o, r, self.clock()) }
            Todo::Cancel(o, there, slug) => {
                note(format!("canceling {there}"));
                let r = h.cancel(&there, &slug).await;
                note(format!("canceling {there} got {r:?}"));
                a().canceled(&o, r, self.clock());
            }
            Todo::Find(o, x, since) => {
                let r = async { let line = h.find(&x, since).await?; self.look(h).await?; Ok((line, h.trades(&x.slug, since).await?)) }.await;
                note(format!("looking for {}: {r:?}", x.key));
                a().found(&o, r, self.clock());
            }
            Todo::Plan(o) => {
                let Some(x) = a().active().find(|x| x.id == o).cloned() else { return };
                let to = &x.to;
                // Lines close at the start, so when a game is moved up, the order leaves.
                if self.m.event(&to.cat, &to.event).await.is_ok_and(|ev| ev.start < to.start - 60_000) { a().leave(&o, "The game starts earlier than planned, so it left the line.", self.clock()); return }
                // Watching a line can wait for its turn. Joining one can't.
                let b = if self.practice.is_none() { self.m.book(&to.slug, 2.5).await.ok() } else if x.part.is_none() { self.m.now(&to.slug, 2.5).await.ok() } else { self.m.peek(&to.slug, 2.5).await.and_then(Result::ok) };
                let v = b.map(|b| others(self.practice.is_some(), b.view(to.long), &x));
                let mut advice = None;
                if x.how == How::Smart && let Some(v) = v.as_ref().filter(|v| v.open) {
                    let maker = lock(&self.maker).clone();
                    let mut trouble = None;
                    match makers::ask(&maker, &makers::question(&x, v, time::now())).await {
                        Says::At(p) => advice = Some(p),
                        Says::Stay => {}
                        Says::Leave => { a().leave(&o, "Your maker took it out of the line.", self.clock()); return self.after() }
                        Says::Nothing(why) => trouble = Some(why),
                    }
                    a().trouble(&o, trouble, self.clock());
                }
                a().planned(&o, v.as_ref(), advice, self.clock());
            }
            Todo::Trace(slug, since) => { let r = h.trades(&slug, since).await; a().gone(&slug, r, self.clock()) }
            Todo::Whole => if let Err(x) = self.look(h).await { a().unseen(x, self.clock()) },
        }
        self.after();
    }
    /// The account as the exchange shows it, and what everything in it is worth.
    async fn look(&self, h: &House) -> Said<()> {
        // One list says what every game in it is worth, so ten accounts cost no more than one.
        if self.practice.is_some() { let l: std::collections::BTreeSet<String> = self.see().bets.into_iter().filter(|b| b.to.game).map(|b| b.to.cat).collect(); for c in l.iter().filter_map(|c| crate::market::cat(c)) { let m = self.m.clone(); self.m.soon(async move { let _ = m.events(c).await; }).await; } }
        let w = h.whole().await?;
        self.saw(w).await;
        Ok(())
    }
    async fn saw(&self, w: Whole) {
        let mut set = tokio::task::JoinSet::new();
        for slug in lock(&self.acc).slugs(&w) {
            let (m, play) = (self.m.clone(), self.practice.is_some());
            set.spawn(async move { if play { return m.worth(&slug).await.map(|(p, end)| (slug, p, end)) } match m.book(&slug, 5.0).await { Ok(b) if b.open => fair(&b).map(|p| (slug, p, false)), _ => m.settled(&slug).await.map(|p| (slug, p, true)) } });
        }
        let prices: Vec<_> = set.join_all().await.into_iter().flatten().collect();
        let mut a = lock(&self.acc);
        a.starts(|t| self.m.glance(&t.event, &t.slug));
        a.saw(w, &prices, self.clock());
    }
    /// Limits are checked against the account, so it can't be more than a few seconds old.
    async fn fresh(&self, h: &House) -> Out<()> {
        if !self.clock().past(lock(&self.acc).at, 15.0) { return Ok(()) }
        let _one = self.run.lock().await;
        self.look(h).await.map_err(|x| { let key = x == Oops::Key; lock(&self.acc).unseen(x, self.clock()); if key { no("Your Polymarket key stopped working, so nothing was sent.") } else { Fail(StatusCode::BAD_GATEWAY, "Polymarket isn’t answering right now, so nothing was sent. Try again in a minute.".into()) } })
    }
    /// Keep at it until it's done, or for as long as someone should wait for an answer. It goes on if the browser hangs up, and the loop does the rest.
    async fn until(self: &App, done: impl Fn(&Real) -> bool + std::marker::Send + 'static) -> bool {
        let (e, end) = (self.clone(), Instant::now() + self.m.secs(12.0));
        let go = tokio::spawn(async move { loop {
            { let _one = e.run.lock().await; e.work().await }
            if done(&lock(&e.acc)) { return true }
            if Instant::now() > end { return false }
            tokio::time::sleep(e.m.secs(0.5)).await;
        } });
        matches!(tokio::time::timeout_at(end.into(), go).await, Ok(Ok(true)))
    }
    /// Take out everything that has to leave, straight away, without waiting for whatever is being asked right now.
    fn pull(self: &App) {
        let l: Vec<Todo> = lock(&self.acc).active().filter(|o| o.quit.is_some()).filter_map(|o| { let p = o.part.as_ref().filter(|p| !p.id.is_empty())?; Some(Todo::Cancel(o.id.clone(), p.id.clone(), p.send.slug.clone())) }).collect();
        for t in l { let e = self.clone(); tokio::spawn(async move { if let Ok(h) = e.house().await { e.step(&h, t).await } }); }
    }
    pub fn start(self: &App) {
        for (_, a) in &lock(&self.players).seats { a.start() }
        let e = self.clone();
        tokio::spawn(async move { while !e.gone.load(Relaxed) {
            if e.owed.load(Relaxed) { e.save(); }
            let c = e.clock();
            lock(&e.acc).rewind(c);
            if lock(&e.acc).due(c, e.watched(c)) { let w = e.clone(); tokio::spawn(async move { if let Ok(_one) = w.run.try_lock() { w.work().await } }); }
            tokio::time::sleep(e.m.secs(1.0)).await;
        } });
    }
    pub async fn target(&self, cat: &str, event: &str, slug: &str) -> Result<(Event, Line), String> {
        let e = self.m.event(cat, event).await?;
        let e = if e.lines.iter().any(|l| l.slug == slug) { e } else { self.m.full(cat, event).await? };
        let l = e.lines.iter().find(|l| l.slug == slug).cloned().ok_or("This market isn’t listed anymore.")?;
        Ok((e, l))
    }
}

/// Everyone else's side of a market where this order waits. The exchange's line has our shares in it, and practice orders are in nobody's line.
pub fn others(practice: bool, mut v: View, o: &Order) -> View {
    let Some(p) = &o.part else { return v };
    if !practice { return v.without(p.send.price, p.send.shares - p.got.shares) }
    // Whoever still sells at our price here has already sold to us.
    v.sell.retain(|x| x.0 > p.send.price + EPS);
    v
}

/// Practice and real money are never in the same file.
fn file(practice: bool) -> &'static str { if practice { "practice-account.json" } else { "account.json" } }

/* ---------- buttons ---------- */
/// A button pressed on our own page, in a browser we let in. Nothing here changes without one.
pub struct Press(());
impl FromRequestParts<App> for Press {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, e: &App) -> Out<Press> {
        let get = |k: &str| p.headers.get(k).and_then(|v| v.to_str().ok());
        let ours = match get("sec-fetch-site") { Some(x) => x == "same-origin", None => get("origin") == Some(&place::site()) };
        if !ours || !e.known(&p.headers) { return Err(Fail(StatusCode::FORBIDDEN, "That didn’t come from our page. Open Willcall from its icon and try once more.".into())) }
        Ok(Press(()))
    }
}
pub fn say(text: impl Into<String>) -> Out { Ok(Json(json!({ "say": text.into() })).into_response()) }
fn connected(e: &App) -> Out<()> { if lock(&e.acc).key.is_empty() { Err(no("Connect your Polymarket account first.")) } else { Ok(()) } }
/// A yes from their passkey, for exactly `what`. Without one, this answer makes the page ask for it and send the same thing again.
fn proof(e: &App, h: &HeaderMap, what: &str) -> Result<(), Response> {
    if e.practice.is_some() { return Ok(()) }
    let mut d = lock(&e.doors);
    if d.passkeys.is_empty() { return Err(no("Make a passkey first. Real money needs one, so nobody else can use it.").into_response()) }
    if let Some(x) = h.get("x-passkey").and_then(|x| x.to_str().ok()) {
        if passkey::proved(&mut d.passkeys, what, x) { let _ = e.keep_doors(&d); return Ok(()) }
        return Err(no("That passkey didn’t work, so nothing changed. Try again.").into_response())
    }
    Err((StatusCode::FORBIDDEN, Json(json!({ "error": "Use your passkey to confirm it’s you.", "prove": passkey::prove(&d.passkeys, what) }))).into_response())
}

#[derive(Deserialize)]
struct Place { state: String }
async fn state(State(e): St, _: Press, Json(b): Json<Place>) -> Out {
    let name = states::name(&b.state).ok_or_else(|| no("Pick a state from the list."))?;
    lock(&e.acc).moved(Some(&b.state), e.clock());
    e.after();
    e.pull();
    say(format!("Saved. You’re in {name}."))
}
#[derive(Deserialize)]
struct Key { id: String, secret: Secret }
async fn connect(State(e): St, _: Press, h: HeaderMap, Json(k): Json<Key>) -> Out {
    if states::name(&e.see().state).is_none() { return Err(no("First say which state you’re in.")) }
    let key = k.id.trim().to_string();
    let us = Us::with(&key, &k.secret).ok_or_else(|| no("That doesn’t look like a key from Polymarket. Copy the Key ID and the Secret Key again, each into its own box."))?;
    if let Err(r) = proof(&e, &h, &format!("connect:{key}")) { return Ok(r) }
    let _one = e.run.lock().await;
    { let a = lock(&e.acc); if !a.key.is_empty() && !a.bad { return Err(no("Your account is already connected. Disconnect it first to use another key.")) } }
    let w = us.whole().await.map_err(|x| match x { Oops::Key => no("Polymarket doesn’t know this key. Check that you copied all of it, or make a new one."), Oops::No(w) => no(&w), _ => Fail(StatusCode::BAD_GATEWAY, "Polymarket isn’t answering right now, so we didn’t keep your key. Try again in a minute.".into()) })?;
    vault::put(KEY, Secret::new(format!("{key}\n{}", k.secret.show().trim()))).await.map_err(|x| { note(format!("the password store refused the key: {x}")); no("Your computer’s password store didn’t take the key, so we didn’t keep it. Unlock it and try again.") })?;
    *e.us.lock().await = Some(Arc::new(House::Real(us)));
    lock(&e.acc).connect("vault".into(), e.clock());
    if !e.save() { lock(&e.acc).key.clear(); e.forget().await; return Err(Fail(StatusCode::INTERNAL_SERVER_ERROR, "We couldn’t write to disk, so we forgot your key. Try again in a minute.".into())) }
    note("connected");
    e.saw(w).await;
    e.after();
    say("Connected. Nothing is bought until you turn real money on and confirm an order.")
}
async fn on(State(e): St, _: Press, h: HeaderMap) -> Out {
    connected(&e)?;
    if let Err(r) = proof(&e, &h, "on") { return Ok(r) }
    lock(&e.acc).begin(e.clock())?;
    e.after();
    say(if e.practice.is_some() { "Betting is on." } else { "Real money is on. Every order still needs your yes." })
}
async fn limits(State(e): St, _: Press, h: HeaderMap, Json(l): Json<Limits>) -> Out {
    connected(&e)?;
    let l = l.check()?;
    // Going lower is always free. Anything higher needs them.
    let up = l.above(lock(&e.acc).limits);
    if up && let Err(r) = proof(&e, &h, &format!("limits:{}:{}:{}", l.risk, l.order, l.day)) { return Ok(r) }
    lock(&e.acc).set_limits(l, e.clock());
    e.after();
    e.pull();
    say("Saved. Your new limits count from now on.")
}
/// It counts from this moment, whatever else is going on or broken, and we keep asking until the exchange confirms.
async fn stop(State(e): St, _: Press) -> Out {
    connected(&e)?;
    e.halt("You pressed Stop everything.");
    let out = |a: &Real| !a.active().any(|o| o.buy);
    let gone = e.until(out).await || out(&lock(&e.acc));
    if e.practice.is_some() { return say("Betting is off, and nothing is in line.") }
    if gone { say("Real money is off, and nothing of ours is in line.") } else { say("Real money is off. Polymarket hasn’t confirmed yet that everything is out of the line, so we keep asking.") }
}
async fn disconnect(State(e): St, _: Press) -> Out {
    connected(&e)?;
    { let mut a = lock(&e.acc); a.stop("You disconnected your account.", e.clock()); a.bye = true }
    e.after();
    e.pull();
    if e.until(|a| a.key.is_empty()).await { say("Your key is deleted here. To end it at Polymarket too, revoke it at polymarket.us/developer.") } else { say("We’ll delete your key as soon as Polymarket confirms that your orders are out of the line. We keep asking.") }
}
async fn leave(State(e): St, _: Press, Path(o): Path<String>) -> Out {
    if !e.take_out(&o, "You took it out of the line.") { return say("That one isn’t in line anymore.") }
    if e.until(move |a| !a.active().any(|x| x.id == o)).await { say("It’s out of the line.") } else { say("It’s leaving the line. We keep asking until Polymarket confirms it.") }
}

#[derive(Deserialize)]
struct Wish { cat: String, event: String, slug: String, long: bool, how: How, usd: f64, /* where to wait */ #[serde(default)] price: Option<f64>, /* the most a maker may offer */ #[serde(default)] max: Option<f64> }
async fn order(State(e): St, _: Press, Json(q): Json<Wish>) -> Out { let price = if q.how == How::Smart { q.max } else { q.price }; go(want(&e, Wish { price, ..q }, None).await?) }
fn go(token: String) -> Out { Ok(Json(json!({ "go": format!("/confirm/{token}") })).into_response()) }
async fn want(e: &App, q: Wish, from: Option<String>) -> Out<String> {
    connected(e)?;
    if q.how == How::Smart && e.practice.is_none() { return Err(no("Makers only work with practice money in this version. Buy now, or wait at your own price.")) }
    let (ev, line) = e.target(&q.cat, &q.event, &q.slug).await?;
    let v = e.m.now(&q.slug, 3.0).await.map_err(|_| away())?.view(q.long);
    let o = Order::buy(secret()[..12].into(), Target::new(&ev, &line, q.long), q.how, q.usd, q.price, 0, &v, e.clock())?;
    offer(e, o, from).await
}
#[derive(Deserialize)]
struct Which { slug: String, long: bool }
async fn sell(State(e): St, _: Press, Json(q): Json<Which>) -> Out { go(part(&e, &q.slug, q.long, None).await?) }
async fn part(e: &App, slug: &str, long: bool, from: Option<String>) -> Out<String> {
    let b = e.see().bet(slug, long).cloned().ok_or_else(|| no("You don’t have that bet anymore."))?;
    let v = e.m.now(slug, 3.0).await.map_err(|_| away())?.view(long);
    offer(e, Order::sell(secret()[..12].into(), &b, &v, e.clock())?, from).await
}
/// Nothing is sent yet. The answer is a page that says exactly what would be.
async fn offer(e: &App, mut o: Order, from: Option<String>) -> Out<String> {
    let h = e.house().await.map_err(|x| if x == Oops::Key { no("Your Polymarket key stopped working. Connect a new one first.") } else { no("Your computer’s password store is locked. Unlock it and try again.") })?;
    let x = h.fit(&o.send()).await.map_err(|x| match x { Oops::No(w) => no(&w), _ => away() })?;
    (o.shares, o.price) = (x.shares, x.price);
    e.fresh(&h).await?;
    // Would it be allowed? Tried on a copy.
    e.see().add(o.clone(), e.clock())?;
    let (token, now) = (secret(), time::now());
    let mut l = lock(&e.deals);
    l.retain(|_, d| now - d.until < 600_000);
    l.insert(token.clone(), Deal { order: o, until: e.clock().after(60.0), used: false, why: None, from });
    Ok(token)
}
fn ready(d: &Deal) -> Out<()> { if d.used { Err(no("You already confirmed this one, and it only goes once.")) } else if !(0..=60_000).contains(&(d.until - time::now())) { Err(no("The minute is up, so nothing was sent. Start again to see the price as it is now.")) } else { Ok(()) } }
fn gone() -> Fail { no("This confirmation isn’t good anymore, so nothing was sent. Start again.") }
async fn yes(State(e): St, _: Press, h: HeaderMap, Path(t): Path<String>) -> Out {
    ready(&e.deal(&t).ok_or_else(gone)?)?;
    if let Err(r) = proof(&e, &h, &format!("yes:{t}")) { return Ok(r) }
    say(begin(&e, &t).await?)
}
/// The only place where an order starts. It takes a yes to get here, or practice money.
async fn begin(e: &App, t: &str) -> Out<String> {
    let o = { let mut l = lock(&e.deals); let d = l.get_mut(t).ok_or_else(gone)?; ready(d)?; d.used = true; if let Some(i) = &d.from { lock(&e.ideas).retain(|x| x.id != *i) } d.order.clone() };
    let id = o.id.clone();
    note(format!("confirmed {id}"));
    let sent = async { let h = e.house().await.map_err(|_| no("We couldn’t get to your Polymarket key, so nothing was sent."))?; e.fresh(&h).await?; Ok::<_, Fail>(lock(&e.acc).add(o, e.clock())?) }.await;
    if let Err(x) = sent { if let Some(d) = lock(&e.deals).get_mut(t) { d.why = Some(x.1.clone()) } return Err(x) }
    e.after();
    let k = id.clone();
    e.until(move |a| !a.active().any(|o| o.id == k && (o.how == How::Now || o.checking() || o.part.is_none()))).await;
    let a = e.see();
    Ok(match a.active().find(|o| o.id == id) {
        Some(o) if o.waits() && o.part.is_some() && !o.checking() => format!("Your order is in line: {} shares of {} at {}, until {}. Nothing is bought until its turn comes.", crate::orders::count(o.left()), o.to.full(), cents(o.part.as_ref().map_or(o.price, |p| p.send.price)), time::when(o.ends, time::now())),
        Some(_) if e.practice.is_some() => "The price is slow to come right now. This bet goes in as soon as it does, or it’s dropped. Look at the account in a minute, and don’t bet it again before that.".into(),
        Some(_) => "Polymarket hasn’t answered yet. We’re finding out what happened, and nothing is sent twice.".into(),
        None => a.orders.iter().find(|o| o.id == id).map_or(String::new(), |o| o.note.clone()),
    })
}

/* ---------- ideas from agents ---------- */
/// They want to see what an idea would cost. It takes the same road as a bet they thought of themselves.
async fn idea(State(e): St, _: Press, Path(id): Path<String>) -> Out {
    let i = e.ideas().into_iter().find(|i| i.id == id).ok_or_else(|| no("That idea isn’t here anymore."))?;
    go(open(&e, i).await?)
}
/// What an idea would cost, as a confirmation that waits for a yes.
async fn open(e: &App, i: Idea) -> Out<String> {
    match i.what { What::Buy { how, usd, price } => want(e, Wish { cat: i.cat, event: i.event, slug: i.slug, long: i.long, how, usd, price, max: None }, Some(i.id)).await, What::Sell => part(e, &i.slug, i.long, Some(i.id)).await }
}
impl Office {
    /// An agent bets, with made-up money. When the account is real this does nothing, and ideas are all an agent has.
    pub async fn try_out(self: &App, i: Idea) -> Result<String, String> {
        if self.practice.is_none() { return Err("This is a real account, and only the customer can bet with it.".into()) }
        let (by, why) = (if self.name.is_empty() { i.by.clone() } else { self.name.clone() }, i.why.clone());
        let t = open(self, i).await.map_err(|x| x.1)?;
        if let Some(d) = lock(&self.deals).get_mut(&t) { (d.order.by, d.order.why) = (by, why) }
        begin(self, &t).await.map_err(|x| x.1)
    }
}
/// What the person can do with any practice account, their own or an agent's.
impl Office {
    /// Back to the first day. The scoreboard remembers that there was a try before this one.
    pub async fn start_over(self: &App) -> Out<()> {
        let Some(House::Practice(p)) = self.practice.as_deref() else { return Err(no("This is a real account.")) };
        let _one = self.run.lock().await;
        p.reset().map_err(|_| no("We couldn’t write that to disk, so nothing changed."))?;
        *lock(&self.acc) = Real::practice(START, self.clock());
        (lock(&self.deals).clear(), lock(&self.ideas).clear());
        self.after();
        Ok(())
    }
    pub fn resume(&self) -> Out<()> { lock(&self.acc).begin(self.clock())?; self.after(); Ok(()) }
    pub fn allow(self: &App, l: Limits) -> Out<()> { let l = l.check()?; lock(&self.acc).set_limits(l, self.clock()); self.after(); self.pull(); Ok(()) }
    /// Its last day. Once this returns, nothing is written in its folder anymore.
    pub async fn retire(&self) { self.gone.store(true, Relaxed); let _one = self.run.lock().await; drop(lock(&self.disk)); }
}
async fn dismiss(State(e): St, _: Press, Path(id): Path<String>) -> Out { lock(&e.ideas).retain(|i| i.id != id); say("Gone.") }

/* ---------- passkeys, agents and the app itself ---------- */
async fn new_passkey(State(e): St, _: Press, h: HeaderMap) -> Out {
    // The first one is free. After that, only someone who already has one can add another.
    if !lock(&e.doors).passkeys.is_empty() && let Err(r) = proof(&e, &h, "passkey") { return Ok(r) }
    let d = lock(&e.doors);
    if d.passkeys.len() >= 5 { return Err(no("You have 5 passkeys already.")) }
    let mut l = lock(&NEXT);
    *l = time::now() + 300_000;
    Ok(Json(passkey::new(&d.passkeys)).into_response())
}
/// Until when a new passkey may be added. Asked for above, used once below.
static NEXT: Mutex<i64> = Mutex::new(0);
async fn add_passkey(State(e): St, _: Press, Json(b): Json<Made>) -> Out {
    if std::mem::take(&mut *lock(&NEXT)) < time::now() { return Err(no("That took too long. Press the button again.")) }
    let p = passkey::add(&b).ok_or_else(|| no("That passkey didn’t work. Nothing changed. Try again."))?;
    let mut d = lock(&e.doors);
    let mut new = d.clone();
    if new.passkeys.iter().any(|x| x.id == p.id) { return Err(no("You already have that passkey.")) }
    new.passkeys.push(p);
    e.keep_doors(&new)?;
    *d = new;
    say("Your passkey is ready.")
}
async fn new_agent(State(e): St, _: Press) -> Out {
    let mut l = lock(&e.local);
    let new = Local { agent: secret(), ..l.clone() };
    write("local.json", &serde_json::to_vec(&new).unwrap_or_default()).map_err(|_| no("We couldn’t write that to disk, so nothing changed."))?;
    *l = new;
    say("Done. Agents that use the old link can’t get in anymore. Agents connected with the command keep working.")
}
/// Another maker. It has to answer a question first, so a mistake in the address shows here and not in the middle of a game.
async fn maker(State(e): St, _: Press, Json(c): Json<Choice>) -> Out {
    let c = if c.url.trim().is_empty() { Choice::default() } else { Choice { url: makers::address(&c.url)? } };
    let said = match makers::ask(&c, &makers::example()).await { Says::At(p) => cents(p), Says::Stay => "to stay where it is".into(), Says::Leave => "to leave the line".into(), Says::Nothing(why) => return Err(no(&format!("We asked that maker about a made-up game, and it didn’t work: {why}. Nothing changed."))) };
    write("maker.json", &serde_json::to_vec(&c).unwrap_or_default()).map_err(|_| no("We couldn’t write that to disk, so nothing changed."))?;
    let own = !c.url.is_empty();
    *lock(&e.maker) = c;
    say(if own { format!("Saved. We asked your maker about a made-up game, and it said {said}.") } else { "Saved. The maker that comes with Willcall moves your orders.".into() })
}
/// Back to the first day of practice.
async fn again(State(e): St, _: Press) -> Out {
    let tried = e.see().history.n > 0;
    e.start_over().await?;
    if tried { crate::players::again(&e) }
    say("You’re back at the start.")
}
async fn quit(State(e): St, _: Press) -> Out { e.bye.notify_one(); say("Willcall is closed. You can close this page too.") }

pub fn routes() -> Router<App> {
    let r = Router::new().route("/api/stop", post(stop)).route("/api/leave/{id}", post(leave)).route("/api/dismiss/{id}", post(dismiss)).route("/api/agent", post(new_agent)).route("/api/quit", post(quit)).route("/api/maker", post(maker))
        .route("/api/limits", post(limits)).route("/api/on", post(on)).route("/api/order", post(order)).route("/api/sell", post(sell)).route("/api/idea/{id}", post(idea)).route("/api/yes/{token}", post(yes));
    if place::practice() { return r.route("/api/practice/reset", post(again)).route("/api/seen", post(crate::morning::got_it)).merge(crate::players::routes()).merge(crate::notebook::routes()).merge(crate::alerts::routes()).merge(crate::season::routes()) }
    // Without these, no key can even be given to us.
    r.route("/api/connect", post(connect)).route("/api/disconnect", post(disconnect)).route("/api/state", post(state)).route("/api/passkey/new", post(new_passkey)).route("/api/passkey/add", post(add_passkey))
}

#[cfg(test)]
mod tests {
    /// Real money only moves through the buttons above, and agents only get the doors that can't spend.
    #[test]
    fn agents_have_no_way_to_bet() {
        let code = include_str!("agents.rs").split("#[cfg(test)]").next().unwrap();
        for word in [".add(", "vault", "Secret", "house(", "polymarket::", "passkey::proved", "Press", "deals", "offer", "begin(", "set_limits", "connect("] { assert!(!code.contains(word), "agents.rs mentions {word}") }
        // In here, an order is only added after a yes (the other time is on a copy), and only `step` sends one.
        let own = include_str!("office.rs").split("#[cfg(test)]").next().unwrap();
        assert_eq!((own.matches(".add(o").count(), own.matches(".place(").count(), own.matches("Ok(Press(()))").count()), (2, 1, 1));
        // An order begins in two places: after the passkey, and for an agent, right after making sure it's practice money.
        let part = |from: &str| own.split(from).nth(1).unwrap().split("\n}").next().unwrap().to_string();
        assert_eq!(own.matches("begin(").count() - own.matches(".begin(").count(), 3);
        let (yes, agent) = (part("async fn yes("), part("pub async fn try_out("));
        assert!(yes.find("proof(").unwrap() < yes.find("begin(").unwrap() && agent.trim_start().lines().nth(1).unwrap().contains("if self.practice.is_none() { return Err("), "{agent}");
        // The practice account comes first wherever an account is asked for, and nothing of ours can put a key next to it.
        assert!(part("async fn house(").trim_start().lines().nth(1).unwrap().contains("if let Some(p) = &self.practice { return Ok(p.clone()) }"));
    }
}
