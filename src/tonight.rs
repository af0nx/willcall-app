//! The first page of someone practicing: what's riding tonight and how it's going, what it takes, and the next games.
//! Nothing here waits for the exchange. Scores come with the lists the app asks for anyway, so they cost no request of their own.
use crate::{faces::{self, Face, Mood, bare}, market::{CATS, Event, Line, Team, lock}, morning, office::App, orders::{Bet, How, Limits, Order, Real, Target, cents, count, money}, pages::{gain, limits, order, shell, stamp}, place::NAME, practice::START, time, welcome};
use axum::response::Response;
use maud::{Html, html};
use serde_json::json;

/* ---------- how a bet stands ---------- */
/// What has to happen for a bet to win.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Need { Win, /* win by this many or more. Zero or less: they may even lose by so many */ By(i64), /* both teams together, at least so many */ Over(i64), /* or at most */ Under(i64), Else }
fn need(to: &Target) -> Need {
    let n = || to.pick.rsplit(' ').next()?.replace('−', "-").parse::<f64>().ok();
    match (to.slug.get(..4), n()) {
        (Some("asc-"), Some(n)) => Need::By((-n).floor() as i64 + 1),
        (Some("tsc-"), Some(n)) => if to.pick.starts_with("Over") { Need::Over(n.floor() as i64 + 1) } else { Need::Under(n.ceil() as i64 - 1) },
        (Some("asc-" | "tsc-"), None) => Need::Else,
        _ => if to.game { Need::Win } else { Need::Else },
    }
}
/// Schools and people are one, teams are many.
fn are(cat: &str) -> &'static str { if ["cbb", "cfb", "tennis"].contains(&cat) { "is" } else { "are" } }
/// In words a friend would use. `good`: it would win if the game ended right now. None: that says nothing yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand { pub now: String, pub need: String, pub good: Option<bool>, /* the game ended, and Polymarket hasn't paid yet */ pub over: bool, /* for the top of the page */ pub head: String }
pub fn stand(to: &Target, g: Option<&Event>, now: i64) -> Stand {
    let (name, be, what) = (bare(&to.pick), are(&to.cat), match to.cat.as_str() { "nhl" | "epl" => "goals", "mlb" => "runs", _ => "points" });
    let score = g.and_then(|g| g.lines.first()).and_then(|l| { let (a, b) = (i64::from(l.long.points?), i64::from(l.short.points?)); Some(if l.short.name == name { (b, a) } else { (a, b) }) });
    let kind = need(to);
    let Some((us, them)) = score else { return Stand { need: match kind {
        Need::Win => "They have to win.".into(), Need::By(0) => "They can’t lose. A tie is enough.".into(), Need::By(k) if k > 0 => format!("They have to win by {k} or more."), Need::By(k) => format!("They can lose by up to {} and it still wins.", -k),
        Need::Over(k) => format!("Both teams together have to score {k} or more."), Need::Under(k) => format!("Both teams together have to stay at {k} or less."), Need::Else => String::new(),
    }, head: match kind { _ if !to.game => to.pick.clone(), Need::Win | Need::By(_) if to.start > now => format!("{name} {}", play(&to.cat, to.start, now)), _ => { let t = begins(&to.cat, to.start, now); format!("{}: {}{}", to.pick, t[..1].to_lowercase(), &t[1..]) } }, ..Stand::default() } };
    let (m, sum, over) = (us - them, us + them, g.is_some_and(Event::over));
    let lead = match m.signum() { 1 => format!("Up {m}"), -1 => format!("Down {}", -m), _ => "Tied".into() };
    let good = match kind { Need::Win => (m != 0).then_some(m > 0), Need::By(k) => Some(m >= k), Need::Over(k) => (over || sum >= k).then_some(sum >= k), Need::Under(k) => (over || sum > k).then_some(sum <= k), Need::Else => None };
    if over { return Stand { now: "Final".into(), need: format!("{}It counts once Polymarket settles the game.", match good { Some(true) => "It looks like it won. ", Some(false) => "It looks like it lost. ", None => "" }), good, over, head: match good { Some(true) => format!("{} won", to.pick), Some(false) => format!("{} lost", to.pick), None => format!("{}: final", to.pick) } } }
    let (now, need) = match kind {
        Need::Win => (lead.clone(), match m.signum() { 1 => "They have to stay in front.", -1 => "They have to come back and win.", _ => "They have to win." }.to_string()),
        Need::By(k) if m >= k => (lead.clone(), match k { 0 => "Even a tie is enough.".into(), 1.. => format!("By {k} is enough."), _ => format!("They can even lose by {}.", -k) }),
        Need::By(k) if k > 0 && m <= 0 => (lead.clone(), format!("They have to win by {k} or more.")),
        Need::By(k) => (lead.clone(), format!("{} {} and it’s there.", k - m, if k > 0 { "more" } else { "closer" })),
        Need::Over(k) => (format!("{sum} {what} so far"), if sum >= k { "That’s enough already.".into() } else { format!("{} more and it’s there.", k - sum) }),
        Need::Under(k) => (format!("{sum} {what} so far"), if sum <= k { format!("It can go up to {k}.") } else { format!("That’s past {k}, so it can’t win anymore.") }),
        Need::Else => (lead.clone(), String::new()),
    };
    let head = if now == lead { format!("{name} {be} {}", lead.to_lowercase()) } else { now.clone() };
    Stand { now, need, good, over, head }
}
/// “3rd quarter, 5:36 left” from the feed's Q3 5:36.
pub fn clock(p: &str) -> String {
    let (code, left) = match p.split_once(' ') { Some((c, t)) if t.contains(':') => (c, Some(t.trim_start_matches('0')).filter(|t| !t.is_empty())), _ => (p, None) };
    let nth = |n: &str| match n { "1" => "1st", "2" => "2nd", "3" => "3rd", "4" => "4th", _ => "5th" }.to_string();
    let part = |k: &str, max: u8| code.strip_prefix(k).filter(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && (1..=max).contains(&(n.as_bytes()[0] - b'0')));
    let what = if let Some(n) = part("Q", 4) { format!("{} quarter", nth(n)) } else if let Some(n) = part("H", 2) { format!("{} half", nth(n)) } else if let Some(n) = part("P", 3) { format!("{} period", nth(n)) } else if let Some(n) = part("S", 5) { format!("{} set", nth(n)) }
        else { match code { "HT" | "Half" => return "Halftime".into(), "OT" | "OT1" | "1OT" => "Overtime".into(), "2OT" | "OT2" => "2nd overtime".into(), "SO" => return "Shootout".into(), "Live" => return "Playing now".into(), _ if p == "Final, overtime" => return "Final, after overtime".into(), _ => return p.to_string() } };
    match left { Some(":00" | "00") if ["Q2", "H1"].contains(&code) => "Halftime".into(), Some(":00" | "00") => format!("End of the {what}"), Some(t) => format!("{what}, {}{t} left", if t.starts_with(':') { "0" } else { "" }), None => what }
}
/// When a game starts, in the words of its sport.
pub fn begins(cat: &str, start: i64, now: i64) -> String {
    let how = match cat { "nba" | "cbb" => "Tips off", "nfl" | "cfb" | "epl" => "Kicks off", "nhl" => "Puck drops", "mlb" => "First pitch", _ => "Starts" };
    if start <= now { format!("Started {}", time::when(start, now).replace("Yesterday", "yesterday")) } else if start - now < 5_400_000 { format!("{how} in {}", time::span(start - now)) } else { format!("{how} {}", time::when(start, now).replace("Tomorrow", "tomorrow")) }
}
/// What a team does then: tip off at 7:00 PM. Schools and people are one, so they get an s.
fn play(cat: &str, start: i64, now: i64) -> String {
    let (verb, one) = (match cat { "nba" | "cbb" => ["tip off", "tips off"], "nfl" | "cfb" | "epl" => ["kick off", "kicks off"], _ => ["play", "plays"] }, are(cat) == "is");
    let when = if start - now < 5_400_000 { format!("in {}", time::span(start - now)) } else { let w = time::when(start, now).replace("Tomorrow", "tomorrow"); match w.rsplitn(3, ' ').collect::<Vec<_>>().as_slice() { [m, h, d] => format!("{} at {h} {m}", d.trim_end_matches(',')), _ => format!("at {w}") } };
    format!("{} {when}", verb[usize::from(one)])
}
/// Hornets and Magic, from “Hornets at Magic, game 2”.
pub fn rivals(title: &str) -> Option<(&str, &str)> { let t = title.split(", game ").next()?; t.split_once(" at ").or_else(|| t.split_once(" vs. ")) }

/* ---------- tickets ---------- */
fn link(to: &Target) -> String { format!("/market/{}/{}/{}", to.cat, to.event, to.slug) }
/// Both teams the way people say them, the visitors first. Ours is marked, and every number says if it moved.
fn teams(to: &Target, g: Option<&Event>, s: &Stand) -> Html {
    let ours = if matches!(need(to), Need::Win | Need::By(_)) { bare(&to.pick) } else { "" };
    let one = |name: &str, points: Option<u32>| html! { div.side.ours[name == ours] { (faces::pick(&to.cat, name).svg("")) span.nm { (name) @if name == ours { span.sr { ", your pick" } } } @if let Some(n) = points { b.pt data-n=(n) { (n) } } } };
    let l = g.and_then(|g| g.lines.first());
    html! { div.versus.score[l.is_some_and(|l| l.long.points.is_some())].done[s.over] {
        @if let Some(l) = l { @let (a, b) = if l.long.home { (&l.short, &l.long) } else { (&l.long, &l.short) }; (one(&a.name, a.points)) (one(&b.name, b.points)) }
        @else if let Some((a, b)) = rivals(&to.title).filter(|_| to.game) { (one(a, None)) (one(b, None)) }
        @else { div.side { (faces::pick(&to.cat, &to.pick).svg("")) span.nm.q { (to.title) } } }
    } }
}
fn percent(p: f64) -> String { format!("{}%", (p * 100.0).round().clamp(1.0, 99.0)) }
/// The chance the price gives them, and a mark where they bought. It slides when the price moves.
fn odds(p: f64, paid: f64) -> Html { let at = |x: f64| format!("{:.1}%", x.clamp(0.0, 1.0) * 100.0); html! { div.odds { div.track aria-hidden="true" { i style={ "width:" (at(p)) } {} s style={ "left:" (at(paid)) } {} } p.sm.mut.split { span { "The price says " b data-n=(format!("{:.3}", p)) { (percent(p)) } } span { "You paid " (cents((paid * 100.0).round() / 100.0)) } } } } }
/// The other half of the ticket: what it pays, and the way out.
fn stub(pays: f64, cost: f64, more: Html) -> Html { html! { div.payout { span.edge { "Practice" } span.sm { "pays" } b.big { (money(pays)) } span.sm { "cost " (money(cost)) } (more) } } }
/// Bought a moment ago by waiting: their turn came.
const TURN: i64 = 15 * 60_000;
fn riding(b: &Bet, g: Option<&Event>, price: Option<f64>, busy: bool, now: i64) -> Html {
    let (to, s) = (&b.to, stand(&b.to, g, now));
    let on = g.is_some_and(|g| g.period.is_some() && !g.over());
    let when = match g.and_then(|g| g.period.as_deref()) { Some(p) => clock(p), None if to.game => begins(&to.cat, to.start, now), None => "Open".into() };
    let turn = b.tale.line > 0.005 && now - b.at < TURN;
    html! { article.tk.on[on].done[s.over] data-key={ (to.slug) (to.long) } {
        div.tk-in {
            div.tk-top { span.when.on[on] { (when) } a.sm href=(link(to)) { @if to.game { (if need(to) == Need::Win { "Who wins" } else { to.pick.as_str() }) } @else { "See the market" } } }
            (teams(to, g, &s))
            @if turn { p.flag data-once={ "turn " (to.slug) (b.at) } { "Your turn came: " (count(b.tale.line)) " shares, no fee." } }
            @if !s.need.is_empty() { p.need { @if !s.now.is_empty() { b.up[s.good == Some(true)].down[s.good == Some(false)] { (s.now) "." } " " } (s.need) } }
            @if let Some(p) = price.filter(|_| !s.over) { (odds(p, b.cost / b.shares.max(0.01))) }
            @if b.to.game && b.to.start <= now && g.is_none() { p.sm.mut { "No score yet. How it ended shows here after Polymarket settles it." } }
        }
        (stub(b.shares, b.cost, html! { @if busy { span.sm { "An order here isn’t finished yet." } } @else if !s.over { button.btn.small type="button" data-do="/api/sell" data-body=(json!({ "slug": to.slug, "long": to.long })) { "Cash out" @if let Some(p) = price { span.nb { (money(b.shares * (p - to.rate * p * (1.0 - p)))) } } } } }))
    } }
}
/// An order in line, and the line itself: the window on the left, and them on their way to it.
pub fn waiting(o: &Order, place: Option<(f64, f64)>, now: i64) -> Html {
    let Some(p) = o.part.as_ref().filter(|_| o.waits() && o.quit.is_none() && !o.checking()) else { return order(o, now) };
    let (to, at) = (&o.to, p.send.price);
    html! { article.tk.wait data-key=(o.id) {
        div.tk-in {
            div.tk-top { span.when { (begins(&to.cat, to.start, now)) } a.sm href=(link(to)) { (to.title) } }
            div.versus { div.side.ours { (faces::pick(&to.cat, &to.pick).svg("")) span.nm { (to.pick) } } }
            p { (count(o.left())) " shares waiting at " b data-n=(at) { (cents(at)) } ", until " (time::when(o.ends, now)) "." }
            @if let Some((n, first)) = place { div.line aria-hidden="true" { i style=(format!("--n:{:.3}", if first > 0.5 { n / first } else { 0.0 })) {} }
                p.sm { @if n < 1.0 { b { "You’re next." } " The next shares sold at this price are yours." } @else { b data-n=(n.round()) { (count(n.round())) } " shares go before yours" @if first > n + 1.0 { ". It was " (count(first.round())) } "." } } }
            @if o.how == How::Smart { p.sm { "Your maker moves it, and never over " (cents(o.price)) "." @if o.trail.len() > 1 { " So far: " (o.trail.iter().map(|p| cents(*p)).collect::<Vec<_>>().join(" → ")) "." } }
                @if let Some(w) = &o.trouble { p.sm.down { "Your maker gave no price: " (w) ". The order stays where it is." } } }
            @if o.got.shares > 0.0 { p.sm { "Bought so far: " (count(o.got.shares)) " shares for " (money(o.got.usd + o.got.fee)) "." } }
        }
        (stub(o.left(), o.most(), html! { button.btn.small type="button" data-do={ "/api/leave/" (o.id) } { "Leave the line" } }))
    } }
}
/// A bet they just made, fresh out of the printer.
pub fn printed(o: &Order, g: Option<&Event>, now: i64) -> Html {
    let to = &o.to;
    html! { article.tk.print data-once={ "print " (o.id) } {
            div.tk-in { div.tk-top { span.when { (if to.game { begins(&to.cat, to.start, now) } else { "Open".into() }) } } (teams(to, g, &stand(to, g, now))) p.sm { (o.note) } }
            (stub(o.got.shares, o.got.usd + o.got.fee, html! {})) }
        p { "Put it somewhere safe. " (if to.game { "When the game is over" } else { "When it’s decided" }) ", how it ended is the first thing you see here. You can close " (NAME) " until then." } }
}

/* ---------- the next games ---------- */
/// What the buttons of the first page bet.
pub const TASTE: f64 = 20.0;
/// Both sides can still win, and someone sells each of them.
fn alive(l: &Line) -> bool { let ok = |p: f64| (0.05..=0.95).contains(&p); l.ask.is_some_and(ok) && l.bid.is_some_and(ok) }
/// The next few games, soonest first, without the ones they're in already. Whatever is being played comes before them, and ends sooner.
fn next(mut l: Vec<Event>, mine: &[&str], most: usize) -> Vec<Event> { l.retain(|e| e.game && !e.over() && !mine.contains(&e.id.as_str()) && e.lines.first().is_some_and(alive)); l.sort_by_key(|e| e.start); l.truncate(most); l }
/// One press goes to the exact cost, and the next one bets.
fn side(e: &App, ev: &Event, l: &Line, long: bool, usd: f64) -> Option<Html> {
    let (team, listed): (&Team, f64) = if long { (&l.long, l.ask?) } else { (&l.short, 1.0 - l.bid?) };
    let p = e.m.costs(&l.slug, long).map_or(listed, |x| x.0);
    let pays = usd / (p + l.fee * p * (1.0 - p));
    Some(html! { button.team type="button" data-do="/api/order" data-body=(json!({ "cat": ev.cat, "event": ev.id, "slug": l.slug, "long": long, "how": "now", "usd": usd })) { (faces::pick(ev.cat, &team.name).svg("")) span.nm { (team.name) } b.chip data-n=(format!("{p:.4}")) { (cents(p)) } span.sm.pays { (money(usd)) " pays " (money(pays.round())) } } })
}
/// What to say while there are no games to show, or the games. Err: a sentence, and if they're only on their way.
pub fn soon(e: &App, mine: &[&str], most: usize) -> Result<Vec<Event>, Option<&'static str>> {
    let got: Vec<_> = CATS.iter().filter(|c| !c.leagues.is_empty()).map(|c| e.m.ready(c)).collect();
    if got.iter().all(Result::is_err) { return Err(e.m.quiet(got.iter().all(|x| x.as_ref().is_err_and(|away| *away)))) }
    // A game can be over since its list came, and its score knows.
    let l = next(got.iter().flatten().flat_map(|l| l.to_vec()).filter(|ev| !e.m.game(&ev.id).is_some_and(|g| g.over())).collect(), mine, most);
    // One kind came and has nothing. The others are still on their way.
    if l.is_empty() && got.iter().any(|x| x.as_ref().is_err_and(|away| !*away)) { return Err(None) }
    Ok(l)
}
fn games(e: &App, l: &Result<Vec<Event>, Option<&'static str>>, usd: f64, now: i64) -> Html { html! {
    @match l {
        Err(None) => { p.sr { "Getting tonight’s games." } ul.cards aria-hidden="true" { @for _ in 0..4 { li.blank { div.side { span {} span {} } div.side { span {} span {} } } } } },
        Err(Some(why)) => p.note { (why) },
        Ok(l) if l.is_empty() => p { "No games are open for bets right now. There’s more than sports: " a href="/markets?cat=politics" { "politics" } ", " a href="/markets?cat=climate" { "weather" } ", " a href="/markets?cat=crypto" { "crypto" } " or " a href="/markets?cat=culture" { "culture" } "." },
        Ok(l) => ul.cards { @for ev in l { li.card data-key=(ev.id) { p.sm { b { (crate::market::cat(ev.cat).map_or("", |c| c.name)) } " " span.mut { (if ev.period.is_some() { "Playing now".into() } else { begins(ev.cat, ev.start, now) }) } span.sr { ", " (ev.title) } } @for long in [!ev.lines[0].long.home, ev.lines[0].long.home] { @if let Some(x) = side(e, ev, &ev.lines[0], long, usd) { (x) } } } } },
    }
} }

/* ---------- you and your agents ---------- */
/// Only what's more than fees and rounding makes anyone happy or sad.
pub fn mood(a: &Real) -> Mood { let x = a.worth().unwrap_or(START) - START; if !a.on { Mood::Asleep } else if x > 5.0 { Mood::Up } else if x < -5.0 { Mood::Down } else { Mood::Calm } }
pub fn portrait(id: &str, a: &Real) -> Face { if id == "you" { faces::you(mood(a)) } else { faces::agent(id, mood(a)) } }
/// The latest thing an agent did and why, in its own words. True: it's its first bet.
fn latest(a: &Real) -> Option<(String, String, i64, bool)> {
    let b = a.bets.iter().max_by_key(|b| b.at)?;
    let why = b.tale.said.iter().rev().find(|s| !s.why.is_empty()).map(|s| s.why.clone()).unwrap_or_default();
    Some((format!("{} on {}", money(b.cost), b.to.pick), why, b.at, a.history.n == 0 && a.bets.len() == 1))
}
/// Someone who never bet anything isn't in front of anyone.
pub fn idle(a: &Real) -> bool { a.history.n == 0 && a.bets.is_empty() && a.active().next().is_none() }
fn crew(a: &Real, others: &[(String, String, Real)]) -> Html {
    let mut l: Vec<(&str, &str, &Real)> = others.iter().map(|(id, name, x)| (id.as_str(), name.as_str(), x)).chain([("you", "You", a)]).collect();
    l.sort_by(|x, y| idle(x.2).cmp(&idle(y.2)).then(y.2.worth().unwrap_or(START).total_cmp(&x.2.worth().unwrap_or(START))));
    html! { section.stack.crew { div.split { h2 { "You and your agents" } a.sm href="/scores" { "Scoreboard" } }
        ol.stack.tight { @for (id, name, x) in &l { li.mate.you[*id == "you"] data-key=(id) { (portrait(id, x).svg("")) div { p.split { b { (name) } b.nb data-n=(format!("{:.2}", x.worth().unwrap_or(START))) { (money(x.worth().unwrap_or(START))) } }
            @if *id != "you" { @match latest(x) {
                Some((what, why, at, first)) => { p.sm { @if first { span.debut data-once={ "first " (id) (at) } { "First bet" } " " } (what) } @if !why.is_empty() { p.sm.bubble data-once={ "said " (id) (at) } { "“" (why) "”" } } },
                None if idle(x) => p.sm.mut { "No bet yet. " a href={ "/agents/" (id) } { "Connect it" } },
                None => p.sm.mut { @if x.on { "Nothing open." } @else { "Paused." } },
            } } } } } }
    } }
}

/* ---------- the page ---------- */
/// The biggest words on the page: the one thing they came for.
fn head(l: &[(&Bet, Stand, bool)], line: &[&Order], new: bool, now: i64) -> (String, String) {
    let (pays, cost) = l.iter().fold((0.0, 0.0), |m, x| (m.0 + x.0.shares, m.1 + x.0.cost));
    let back = match l.len() { 0 => String::new(), 1 => format!("If {}, {} comes back.", if need(&l[0].0.to) == Need::Win { "they win" } else { "it wins" }, money(pays)), 2 => format!("If both win, {} comes back. They cost {}.", money(pays), money(cost)), n => format!("If all {n} win, {} comes back. They cost {}.", money(pays), money(cost)) };
    let on: Vec<_> = l.iter().filter(|x| x.2).collect();
    match (l, on.as_slice(), line) {
        (_, [x], _) => (x.1.head.clone(), back),
        (_, [_, _, ..], _) => { let good = on.iter().filter(|x| x.1.good == Some(true)).count(); (if on.iter().all(|x| x.1.good.is_some()) { format!("{good} of {} going your way", on.len()) } else { format!("{} of your games are on", on.len()) }, back) }
        ([x], ..) => (x.1.head.clone(), if x.1.over { String::new() } else { back }),
        ([_, ..], ..) => (format!("{} bets riding{}", l.len(), if l.iter().all(|x| x.0.to.game && x.0.to.start < now + 57_600_000) { " tonight" } else { "" }), back),
        (_, _, [o]) => (format!("In line for {}", o.to.pick), "If your turn doesn’t come, you pay nothing.".into()),
        (_, _, [_, ..]) => (format!("In line for {} bets", line.len()), "The ones whose turn doesn’t come cost nothing.".into()),
        _ if new => ("Who wins?".into(), String::new()),
        _ => ("Nothing riding".into(), "That’s fine too. Passing is part of it.".into()),
    }
}
pub async fn page(e: &App) -> Response {
    let (a, now) = (e.watch(), time::now());
    let others: Vec<(String, String, Real)> = lock(&e.players).seats.iter().map(|(p, x)| (p.id.clone(), p.name.clone(), x.see())).collect();
    let (line, new) = (a.active().collect::<Vec<_>>(), a.orders.is_empty() && a.bets.is_empty() && a.history.n == 0);
    let games_of: Vec<Option<Event>> = a.bets.iter().map(|b| e.m.game(&b.to.event)).collect();
    let mut l: Vec<_> = a.bets.iter().zip(&games_of).map(|(b, g)| (b, stand(&b.to, g.as_ref(), now), g.as_ref().is_some_and(|g| g.period.is_some() && !g.over()), g.as_ref())).collect();
    // What's being played first, then what comes sooner, and questions without a start at the end.
    l.sort_by_key(|x| (!x.2, !x.0.to.game, x.0.to.start));
    let (mine, usd) = (a.bets.iter().map(|b| b.to.event.as_str()).chain(line.iter().map(|o| o.to.event.as_str())).collect::<Vec<_>>(), a.limits.map_or(TASTE, |l| l.order.min(TASTE)));
    let next = soon(e, &mine, if new { 6 } else if l.is_empty() { 4 } else { 2 });
    let night = morning::since(e, &a, &others, now);
    let (mut title, mut sub) = head(&l.iter().map(|x| (x.0, x.1.clone(), x.2)).collect::<Vec<_>>(), &line, new, now);
    let rest = rest(&a);
    if let Some(n) = &night { (title, sub) = (n.title.clone(), String::new()) } else if let Some((what, _)) = rest.filter(|_| l.is_empty() && line.is_empty()) { (title, sub) = (what.into(), String::new()) }
    // Just opened, with bets from before: how they ended is on its way.
    let old = !a.bets.is_empty() && a.fails == 0 && now - a.at > 90_000;
    let worth = a.worth().unwrap_or(START);
    shell(&title, "home", if old || next.as_ref().is_err_and(Option::is_none) { 1 } else { 5 }, html! { div.stack.wide.night {
        div { h1 { (title) } @if new && rest.is_none() && night.is_none() { p { "Pick a team. It’s " (money(usd)) " of made-up money at the real price, and you see the exact cost first." } } @else if !sub.is_empty() { p { (sub) } } }
        (welcome::trouble(e))
        @if a.fails > 0 { p.note { "We can’t reach Polymarket’s prices, so this is how things were at " (time::clock(a.at)) "." } }
        @if old { p.note { "Looking at how your bets are doing. This was " (time::span(now - a.at)) " ago." } }
        @if let Some(n) = night { (n.body) }
        (crate::table::line(e))
        div.cols.new[new] {
            div.stack.wide {
                @if !l.is_empty() { section.stack aria-label="Riding" { @for (b, _, _, g) in &l { (riding(b, *g, a.price(&b.to.slug, b.to.long), line.iter().any(|o| o.to.slug == b.to.slug), now)) } } }
                @if !line.is_empty() { section.stack { h2 { "In line" } @for o in &line { (waiting(o, e.queue(o), now)) } } }
                @if let Some((what, why)) = rest { section.rest { (faces::you(Mood::Asleep).svg("big")) div { @if title != what { h2 { (what) } } p { (why) } } @if !a.on { button.btn type="button" data-do="/api/on" { "Turn betting on" } } } }
                @else { section.stack { @if !new { h2 { "Coming up" } } (games(e, &next, usd, now)) p { a href="/markets" { "All games and markets" } } } }
            }
            div.stack.wide {
                @if !others.is_empty() { (crew(&a, &others)) }
                @if new { (doors(e, others.is_empty())) } @else { (till(&a, worth, others.is_empty(), now)) }
            }
        }
    } })
}
/// Why there's nothing to press: they said stop, or their own limit did. Either way it's good news, and nobody is asked to come back sooner.
fn rest(a: &Real) -> Option<(&'static str, &'static str)> { if !a.on { Some(("Betting is off", "Nothing new can be bought, and what you have stays.")) } else if a.day.hit { Some(("That’s it for today", "You reached your limit for the day, and it did its job. Nothing new until tomorrow.")) } else { None } }
/// The other ways in, for someone who just got here.
fn doors(e: &App, alone: bool) -> Html { html! { ul.doors {
    @if alone { li { div.pair { (faces::agent("claude", Mood::Calm).svg("")) (faces::agent("codex", Mood::Up).svg("")) } p { b { "Have an AI agent?" } " Give it $10,000 too, and see who does better." br; a href="/agents" { "Add an agent" } } } }
    (crate::table::door(e))
    li { div.pair { (faces::pick("", "Yes").svg("")) } p { b { "Bet with real money already?" } " Bring your bets, and see if you were good or lucky." br; a href="/notebook" { "Open your notebook" } } }
    li { div.pair { (faces::you(Mood::Calm).svg("")) } p { b { "You start with " (money(START)) "." } " None of it is real, and nothing you do here reaches Polymarket." br; a href="/how" { "How it works" } } }
} } }
/// The money, the limits, and everything that happened, folded until someone asks.
fn till(a: &Real, worth: f64, alone: bool, now: i64) -> Html {
    let entry = |n: &crate::orders::Note| html! { li { span.mut.sm { (stamp(n.at, now)) } span { (n.text) } } };
    let Limits { risk, order, day } = a.limits.unwrap_or_default();
    let w = a.waited;
    html! { section.stack.till { h2 { "Your money" }
        dl.sum.long { div.total { dt { "in all" @if (worth - START).abs() > 0.004 { (if worth > START { ", up " } else { ", down " }) (money((worth - START).abs())) } } dd data-n=(format!("{worth:.2}")) { (money(worth)) } } div { dt { "free to bet" } dd { (money(a.seen.as_ref().map_or(0.0, |w| w.cash))) } } div { dt { "riding, and in line" } dd { (money(a.risk())) } } }
        @if w.got > 0.0 { p.sm { "Waiting in line: " (count(w.got)) " of " (count(w.asked)) " shares came, for " b { (money(w.saved.abs())) (if w.saved < 0.0 { " more" } else { " less" }) } " than buying right away." } }
        p { a href="/results" { "Your results" } @if a.history.n > 0 { " · " a href="/week" { "Your week as a picture" } } }
        details { summary { "Limits: " (money(order)) " a bet, " (money(risk)) " at once" } div.stack { p.sm { "Today: " (gain(a.day.won)) ". Betting stops at " span.nb { "−" (money(day)) } "." } (limits(a, false, "/api/limits"))
            div.row { @if a.on { button.btn.small.stop type="button" data-do="/api/stop" { "Stop everything" } } button.btn.small type="button" data-do="/api/practice/reset" data-ask={ "Start over with " (money(START)) "? Your practice bets, orders and history are deleted." } { "Start over" } } } }
        @if !a.log.is_empty() { details { summary { "Everything that happened" } ul.list.log { @for n in a.log.iter().take(60) { (entry(n)) } } } }
        @if alone { p.sm { "Have an AI agent? " a href="/agents" { "Give it $10,000 too" } "." } }
    } }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_798_045_200_000;
    fn to(slug: &str, pick: &str) -> Target { Target { cat: "nba".into(), league: "nba".into(), event: "g".into(), slug: slug.into(), title: "Hornets at Magic".into(), pick: pick.into(), long: true, start: NOW + 3_600_000, rate: 0.0695, tick: 0.01, game: true } }
    fn game(us: u32, them: u32, period: &str) -> Event {
        let t = |name: &str, home: bool, n: u32| Team { name: name.into(), home, points: Some(n), ..Team::default() };
        Event { id: "g".into(), title: "Hornets at Magic".into(), cat: "nba", league: "nba".into(), start: NOW - 1, end: None, game: true, score: None, period: Some(period.into()), lines: vec![Line { slug: "aec-g".into(), name: String::new(), bid: Some(0.4), ask: Some(0.41), fee: 0.0695, tick: 0.01, desc: String::new(), long: t("Hornets", false, us), short: t("Magic", true, them) }] }
    }
    fn says(slug: &str, pick: &str, us: u32, them: u32) -> (String, Option<bool>) { let s = stand(&to(slug, pick), Some(&game(us, them, "Q3 5:36")), NOW); (format!("{}. {}", s.now, s.need), s.good) }
    #[test]
    fn what_it_takes_before_the_game() {
        let n = |slug: &str, pick: &str| stand(&to(slug, pick), None, NOW).need;
        assert_eq!([n("aec-g", "Hornets"), n("asc-g-pos-3pt5", "Hornets +3.5"), n("asc-g-pos-3pt5", "Magic −3.5"), n("asc-g-pos-0pt5", "Hornets +0.5"), n("tsc-g-207pt5", "Over 207.5"), n("tsc-g-207pt5", "Under 207.5")],
            ["They have to win.", "They can lose by up to 3 and it still wins.", "They have to win by 4 or more.", "They can’t lose. A tie is enough.", "Both teams together have to score 208 or more.", "Both teams together have to stay at 207 or less."].map(String::from));
        let head = |slug: &str, pick: &str, cat: &str, m: i64| stand(&Target { cat: cat.into(), start: NOW + m * 60_000, ..to(slug, pick) }, None, NOW).head;
        assert_eq!([head("aec-g", "Hornets", "nba", 60), head("asc-g-pos-3pt5", "Hornets +3.5", "nba", 180), head("aec-g", "Duke", "cbb", 24 * 60), head("aec-g", "Rangers", "nhl", 3 * 24 * 60), head("tsc-g-207pt5", "Over 207.5", "nba", 180), head("aec-g", "Hornets", "nba", -5)],
            ["Hornets tip off in 1 h", "Hornets tip off at 3:00 PM", "Duke tips off tomorrow at 12:00 PM", "Rangers play Sat at 12:00 PM", "Over 207.5: tips off 3:00 PM", "Hornets: started 11:55 AM"].map(String::from));
    }
    #[test]
    fn what_it_takes_right_now() {
        assert_eq!(says("aec-g", "Hornets", 88, 82), ("Up 6. They have to stay in front.".into(), Some(true)));
        // The same score from the other side.
        assert_eq!(says("aec-g", "Magic", 88, 82), ("Down 6. They have to come back and win.".into(), Some(false)));
        assert_eq!(says("aec-g", "Hornets", 80, 80), ("Tied. They have to win.".into(), None));
        assert_eq!(says("asc-g-pos-3pt5", "Hornets +3.5", 80, 82), ("Down 2. They can even lose by 3.".into(), Some(true)));
        assert_eq!(says("asc-g-pos-3pt5", "Hornets +3.5", 76, 82), ("Down 6. 3 closer and it’s there.".into(), Some(false)));
        assert_eq!(says("asc-g-pos-3pt5", "Magic −3.5", 80, 82), ("Up 2. 2 more and it’s there.".into(), Some(false)));
        assert_eq!(says("asc-g-pos-3pt5", "Magic −3.5", 82, 80), ("Down 2. They have to win by 4 or more.".into(), Some(false)));
        assert_eq!(says("asc-g-pos-3pt5", "Magic −3.5", 78, 82), ("Up 4. By 4 is enough.".into(), Some(true)));
        assert_eq!(says("tsc-g-207pt5", "Over 207.5", 72, 70), ("142 points so far. 66 more and it’s there.".into(), None));
        assert_eq!(says("tsc-g-207pt5", "Over 207.5", 108, 100), ("208 points so far. That’s enough already.".into(), Some(true)));
        assert_eq!(says("tsc-g-207pt5", "Under 207.5", 107, 100), ("207 points so far. It can go up to 207.".into(), None));
        assert_eq!(says("tsc-g-207pt5", "Under 207.5", 108, 100), ("208 points so far. That’s past 207, so it can’t win anymore.".into(), Some(false)));
        assert_eq!(stand(&to("aec-g", "Hornets"), Some(&game(88, 82, "Q3 5:36")), NOW).head, "Hornets are up 6");
    }
    #[test]
    fn over_is_not_paid_yet() {
        let s = |slug: &str, pick: &str| { let s = stand(&to(slug, pick), Some(&game(108, 101, "Final")), NOW); (s.good, s.over, s.head) };
        assert_eq!([s("aec-g", "Hornets"), s("aec-g", "Magic"), s("tsc-g-207pt5", "Over 207.5"), s("tsc-g-207pt5", "Under 207.5")], [(Some(true), true, "Hornets won".into()), (Some(false), true, "Magic lost".into()), (Some(true), true, "Over 207.5 won".into()), (Some(false), true, "Under 207.5 lost".into())]);
        assert!(stand(&to("aec-g", "Hornets"), Some(&game(108, 101, "Final")), NOW).need.contains("once Polymarket settles"));
    }
    #[test]
    fn the_clock_in_words() {
        assert_eq!(["Q3 5:36", "Q1 0:00", "Q2 0:00", "HT", "H1 0:00", "H2 12:04", "P2", "OT 2:11", "2OT 0:31", "Q4 00:41", "SO", "Live", "Final, overtime", "Top 5th", "Q9 1:00"].map(clock),
            ["3rd quarter, 5:36 left", "End of the 1st quarter", "Halftime", "Halftime", "Halftime", "2nd half, 12:04 left", "2nd period", "Overtime, 2:11 left", "2nd overtime, 0:31 left", "4th quarter, 0:41 left", "Shootout", "Playing now", "Final, after overtime", "Top 5th", "Q9 1:00"].map(String::from));
        assert_eq!([("nba", 25), ("nhl", 25), ("nfl", 180), ("mlb", 60 * 24), ("tennis", 180)].map(|(c, m)| begins(c, NOW + m * 60_000, NOW)), ["Tips off in 25 min", "Puck drops in 25 min", "Kicks off 3:00 PM", "First pitch tomorrow 12:00 PM", "Starts 3:00 PM"].map(String::from));
        assert_eq!((rivals("Hornets at Magic, game 2"), rivals("Alabama vs. Ohio State"), rivals("Will it rain?")), (Some(("Hornets", "Magic")), Some(("Alabama", "Ohio State")), None));
    }
    #[test]
    fn the_top_of_the_page_says_what_they_came_for() {
        let bet = |pick: &str| serde_json::from_value::<Bet>(json!({ "cat": "nba", "league": "nba", "event": "g", "slug": "aec-g", "title": "Hornets at Magic", "pick": pick, "long": true, "start": NOW + 3_600_000, "rate": 0.0695, "tick": 0.01, "game": true, "shares": 50.0, "cost": 20.5, "at": NOW, "low": null })).unwrap();
        let (a, b) = (bet("Hornets"), bet("Magic"));
        let st = |b: &Bet, g: Option<&Event>| stand(&b.to, g, NOW);
        let (up, tied) = (game(88, 82, "Q3 5:36"), game(80, 80, "HT"));
        let h = |l: &[(&Bet, Stand, bool)], new: bool| head(l, &[], new, NOW);
        assert_eq!(h(&[(&a, st(&a, Some(&up)), true)], false), ("Hornets are up 6".into(), "If they win, $50 comes back.".into()));
        assert_eq!(h(&[(&a, st(&a, Some(&up)), true), (&b, st(&b, Some(&up)), true)], false), ("1 of 2 going your way".into(), "If both win, $100 comes back. They cost $41.".into()));
        assert_eq!(h(&[(&a, st(&a, Some(&up)), true), (&b, st(&b, Some(&tied)), true)], false).0, "2 of your games are on");
        assert_eq!(h(&[(&a, st(&a, None), false), (&b, st(&b, None), false)], false).0, "2 bets riding tonight");
        // Nobody is told to bet when there's nothing there.
        assert_eq!((h(&[], true).0.as_str(), h(&[], false).0.as_str(), h(&[], false).1.contains("fine")), ("Who wins?", "Nothing riding", true));
    }
}
