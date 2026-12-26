//! The league's pages: the table people show around, what the players don't agree on today, how last night went, and who's in.
//! What an AI wrote is somebody else's words. It's drawn as text, in quotes, and never as anything else.
use crate::{brains::{self, Line, SERVICES, Service, TYPICAL}, league::{self, Answer, Came, Game, HOUSE, Kind, Pick, Player, Round, Row, SEATS, Season, code, short_day}, market::{cat, lock}, office::App, faces::{self, Face, Mood}, orders::{cents, money}, pages::{self, gain, oops, shell, stranger}, players::plain, results::{ENOUGH, Word}, scores, place::NAME, season::{self, Desk, SPORTS, TIMES, Who, cost}, time, welcome};
use axum::{Router, extract::{Path, Query, State}, http::{HeaderMap, header}, response::{IntoResponse, Response}, routing::get};
use maud::{Html, html};
use serde::Deserialize;
use serde_json::json;

fn dollars(c: i64) -> String { money(c as f64 / 100.0) }
/// Without the cents, unless they're all there is.
fn round(c: i64) -> String { if c.abs() < 100 { dollars(c) } else { money((c as f64 / 100.0).round()) } }
fn some(n: usize, what: &str) -> String { format!("{n} {what}{}", if n == 1 { "" } else { "s" }) }
fn both(l: &[&str]) -> String { match l { [] => String::new(), [a] => a.to_string(), [l @ .., z] => format!("{} and {z}", l.join(", ")) } }
/// A name inside a sentence. Two players of the house have a name that reads like one.
fn called(p: &Player) -> String { if [Kind::Favorite, Kind::Home].contains(&p.kind) { format!("“{}”", p.name) } else { p.name.clone() } }
/// The same, but not at the start of one.
fn mid(p: &Player) -> String { if p.kind == Kind::Coin { "a coin".into() } else { called(p) } }
fn record(r: &Row) -> String { format!("{}–{}", r.count(true), r.count(false)) }
/// The same, or how many picks it has when none is over yet.
fn tally(r: &Row) -> String { if r.over() > 0 { record(r) } else if r.open() > 0 { some(r.open(), "pick") } else { "no picks".into() } }
/// Its place in the table. The same money is the same place, and nobody has one before a game is over.
pub fn place(s: &Season, t: &[Row], r: &Row) -> String { if s.finished() == 0 || r.who.left.is_some() { String::new() } else { (1 + t.iter().filter(|x| x.who.left.is_none() && x.money() > r.money()).count()).to_string() } }
/// Happy when it's ahead and sad when it's behind. Less than $5 moves nobody, and whoever is out is asleep.
fn mood(made: i64) -> Mood { match made { 501.. => Mood::Up, ..=-501 => Mood::Down, _ => Mood::Calm } }
fn feels(r: &Row) -> Mood { if r.who.left.is_some() { Mood::Asleep } else { mood(r.made()) } }
/// Three players have a face of their own, and an AI is a robot. Two robots of the same color look like one, so whoever came later changes.
fn face(s: &Season, p: &Player, m: Mood) -> Face {
    match p.kind { Kind::Coin => return faces::penny(m), Kind::Favorite => return faces::finger(m), Kind::Home => return faces::house(m), Kind::Model | Kind::Agent => {} }
    let mut worn: Vec<&str> = vec![];
    for x in s.players.iter().filter(|x| x.kind.ai()) {
        let id = (0..60).map(|i| if i == 0 { x.id.clone() } else { format!("{} {i}", x.id) }).find(|i| !worn.contains(&faces::coat(i))).unwrap_or_else(|| x.id.clone());
        if x.id == p.id { return faces::agent(&id, m) }
        worn.push(faces::coat(&id));
    }
    faces::agent(&p.id, m)
}
/// 12:00 PM, for minutes after midnight.
pub fn hour(min: u32) -> String { format!("{}:{:02} {}", (min / 60 + 11) % 12 + 1, min % 60, if min < 720 { "AM" } else { "PM" }) }

/* ---------- in words ---------- */
/// What the table says right now. It never calls anyone good.
fn headline(s: &Season) -> String {
    let t: Vec<Row> = s.table().into_iter().filter(|r| r.who.left.is_none()).collect();
    if s.on() && t.len() < 2 && !s.rounds.is_empty() { return "A league needs two players".into() }
    let ([a, b, ..], true) = (t.as_slice(), s.finished() > 0) else { return match s.rounds.as_slice() { [] if s.missed.is_empty() => "Today’s sheet is on its way", [] => "The first sheet is still to come", [r] if r.seal.is_empty() => "The first picks are coming in", _ => "The first picks are in" }.into() };
    let (who, lead, ais) = (called(a.who), a.money() - b.money(), t.iter().filter(|r| r.who.kind.ai()).count());
    if s.ended.is_some() && s.rounds.iter().all(|r| r.results.len() == r.card.games.len()) { return if a.made() <= 0 { "Nobody made money this season".into() } else if lead == 0 { "The season ended in a tie".into() } else { format!("{who} won the season") } }
    if lead == 0 { return if t.iter().all(|r| r.money() == a.money()) { "All square".into() } else { format!("{who} and {} are tied", mid(b.who)) } }
    if a.bets.is_empty() { return format!("{who} leads by not betting") }
    if a.made() <= 0 { return format!("Everyone’s losing, and {} the least", mid(a.who)) }
    if !a.who.kind.ai() && ais > 0 { return format!("{who} is ahead of {}", if ais == 1 { "the AI" } else { "every AI" }) }
    format!("{who} leads by {}", round(lead))
}
/// The most finished games any player has. Until that's enough, nobody can say anything.
fn games(s: &Season) -> usize { s.players.iter().map(|p| s.row(p).over()).max().unwrap_or(0) }
/// Whoever does better than luck explains, once there are enough games to say so.
fn good(e: &App, s: &Season) -> Vec<String> {
    if games(s) < ENOUGH { return vec![] }
    let (t, tries) = (s.table(), tries(s));
    t.iter().filter(|r| e.league.verdict(&s.id, r, tries).word == Word::More).map(|r| called(r.who)).collect()
}
/// Luck, in plain words, under every table and in every text to post.
fn caveat(s: &Season, good: &[String]) -> String {
    let n = games(s);
    if n == 0 { return format!("No game is over yet, and it takes {ENOUGH} before a table says anything.") }
    if n < ENOUGH { return format!("It could all be luck. It takes {ENOUGH} finished games before a table says anything, and we’re at {n}.") }
    if good.is_empty() { "Luck can explain everyone who’s ahead.".into() } else { format!("{} {} doing better than luck easily explains, so far.", both(&good.iter().map(String::as_str).collect::<Vec<_>>()), if good.len() == 1 { "is" } else { "are" }) }
}
fn tries(s: &Season) -> usize { s.players.iter().filter(|p| s.row(p).over() > 0).count().max(1) }
/// Who came after the others had closed, and when. They knew more by then, so it's said wherever their picks are shown.
fn later<'a>(s: &'a Season, r: &Round) -> Vec<(&'a Player, i64)> { r.hands.iter().map(|h| &h.answer).filter(|a| a.at > r.card.until).filter_map(|a| Some((s.players.iter().find(|p| p.id == a.player)?, a.at))).collect() }
fn after(s: &Season, r: &Round) -> Option<String> { let l: Vec<String> = later(s, r).iter().map(|(p, t)| format!("{} at {}", p.name, time::clock(*t))).collect(); (!l.is_empty()).then(|| format!("Picked later, at the prices of that moment: {}.", l.join(", "))) }
/// For the page, where a time doesn't break in two lines.
fn whole(t: &str) -> String { t.replace(" AM", "\u{a0}AM").replace(" PM", "\u{a0}PM") }
/// What to post with the picture. Nothing an AI wrote is in it.
fn post(s: &Season, luck: &str) -> String {
    let t = s.table();
    let mut o = vec![format!("{}. Day {} of my AI betting league: same games, real prices, $10,000 each in made-up money.", headline(s), s.rounds.len()), String::new()];
    o.extend(t.iter().filter(|r| r.who.left.is_none()).map(|r| match place(s, &t, r) { p if p.is_empty() => format!("{}: {}", r.who.name, tally(r)), p => format!("{p}. {} {} ({})", r.who.name, round(r.money()), tally(r)) }));
    o.extend([String::new(), luck.into()]);
    if let Some(r) = s.last().filter(|r| !r.seal.is_empty()) { o.push(format!("{} picks are sealed: {}", short_day(&r.card.day), code(r.end()))); o.extend(after(s, r)) }
    o.join("\n")
}
/// What the picture shows. The page's own script draws it: a ticket with everyone's face, and a stamp that says what it's worth. Whoever saw it doesn't have the page, so a player that came after the others has that next to its name.
fn card(s: &Season, good: &[String]) -> String {
    let (t, n) = (s.table(), games(s));
    let late = |id: &str| s.rounds.iter().any(|r| r.own(id).is_some_and(|t| t > r.card.until));
    let rows: Vec<_> = t.iter().filter(|r| r.who.left.is_none()).map(|r| json!({ "place": place(s, &t, r), "face": face(s, r.who, feels(r)).json(), "name": r.who.name, "record": tally(r) + if !late(&r.who.id) { "" } else if r.over() > 0 { ", picked later" } else { ", made later" }, "money": round(r.money()), "up": r.made().signum() })).collect();
    json!({ "app": NAME, "file": format!("ai-league-day-{}.png", s.rounds.len()), "head": "My AI betting league", "when": format!("Day {}. $10,000 each to start", s.rounds.len()), "line": headline(s), "rows": rows, "me": faces::you(Mood::Calm).json(), "code": s.last().map_or(String::new(), |r| format!("{} picks, sealed: {}", short_day(&r.card.day), code(r.end()))),
        "luck": if (1..ENOUGH).contains(&n) { format!("{n} of the {ENOUGH} finished games it takes before a table says anything.") } else { caveat(s, good) }, "stamp": if n == 0 { "Sealed" } else if good.is_empty() { "Could be luck" } else { "So far" } }).to_string()
}

/* ---------- the table ---------- */
fn board(e: &App, s: &Season, now: i64) -> Html {
    let (t, tries) = (s.table(), tries(s));
    // Someone who skips days can wait for the games they like. So as soon as anyone missed one, it's next to every name.
    let days: Vec<(usize, usize)> = t.iter().map(|r| s.days(r.who, now)).collect();
    let gaps = days.iter().any(|(n, of)| n < of);
    let paid = t.iter().any(|r| spent(s, &r.who.id) > 0);
    html! { section.marquee aria-label="The table" {
        div.stub { b.mid { "Day " (s.rounds.len()) } span { (some(s.finished(), "game")) " finished" } }
        table.board.fresh[s.finished() == 0] { thead { tr { th scope="col" { span.sr { "Place" } } th scope="col" { "Player" } th scope="col" { "Money" } th scope="col" { "Won–lost" } th.wide-only scope="col" { "Per $100 bet" } @if paid { th.wide-only scope="col" { "AI bill" } } th scope="col" { "Skill or luck?" } } }
            tbody { @for (r, (n, of)) in t.iter().zip(&days) { @let v = e.league.verdict(&s.id, r, tries); @let (word, why) = scores::words(&v); @let no = place(s, &t, r); tr.first[no == "1"].gone[r.who.left.is_some()] {
                td.no { (no) }
                th scope="row" { div.side { (face(s, r.who, feels(r)).svg("")) div { a href={ "/league/who/" (r.who.id) } { (r.who.name) } @if let Some(d) = &r.who.left { span.sm.mut { " left on " (short_day(d)) } } @else if !r.who.from.is_empty() && s.rounds.first().is_some_and(|x| x.card.day != r.who.from) { span.sm.mut { " since " (short_day(&r.who.from)) } } @if gaps && *of > 0 { div.sm.mut { (n) " of " (some(*of, "day")) } } } } }
                td.now { b { (dollars(r.money())) } @if r.over() > 0 { " " span.nb { (gain(r.made() as f64 / 100.0)) } } }
                td.rec { @if r.over() > 0 { (record(r)) " " } @if r.open() > 0 { span.sm.mut.nb { (r.open()) " open" } } @else if r.over() == 0 { span.mut { "–" } } }
                td.wide-only { @match r.per() { Some(x) => (gain(x / 100.0)), None => span.mut { "–" } } }
                @if paid { td.wide-only { @if r.who.kind == Kind::Model { (cost(spent(s, &r.who.id))) } @else { span.mut { "–" } } } }
                td.luck { @if v.word == Word::Early { span.sm { "Too early: " (v.games) " of " (ENOUGH) " games" } span.meter aria-hidden="true" { i style=(format!("width:{}%", v.games * 100 / ENOUGH)) {} } } @else { b { (word) } " " span.sm.mut { (why) } } }
            } } } }
    } }
}
/// What a player's answers cost in real money, all season.
fn spent(s: &Season, id: &str) -> u64 { s.rounds.iter().flat_map(|r| r.answers()).filter(|a| a.player == id).map(|a| a.spent).sum() }

/* ---------- one round ---------- */
/// Everyone who took this side, or passed. Whoever has something to say comes first.
pub fn takers<'a>(s: &'a Season, r: &'a Round, g: &Game, side: Option<u8>) -> Vec<(&'a Player, &'a Pick)> {
    let mut l: Vec<_> = r.answers().filter_map(|a| Some((s.players.iter().find(|p| p.id == a.player)?, a.picks.iter().find(|k| k.game == g.n && k.side == side)?))).collect();
    l.sort_by_key(|x| !x.0.kind.ai());
    l
}
/// How much they fight over a game: AIs against AIs first, then an AI against the house, and then the house with itself.
fn heat(s: &Season, r: &Round, g: &Game) -> (usize, bool, usize) {
    let (a, b) = (takers(s, r, g, Some(0)), takers(s, r, g, Some(1)));
    let ai = |l: &[(&Player, &Pick)]| l.iter().filter(|x| x.0.kind.ai()).count();
    let split = a.len().min(b.len());
    (ai(&a).min(ai(&b)), split > 0 && ai(&a) + ai(&b) > 0, split)
}
fn half(s: &Season, r: &Round, g: &Game, i: usize) -> Html {
    let (t, l) = (&g.sides[i], takers(s, r, g, Some(i as u8)));
    let house: Vec<&Player> = l.iter().filter(|x| !x.0.kind.ai()).map(|x| x.0).collect();
    let bet = r.results.iter().find(|x| x.game == g.n).map(|x| { let k = Pick { game: g.n, side: Some(i as u8), chance: None, why: String::new(), bought: None }; let b = league::Bet { card: &r.card, at: r.card.at, game: g, pick: &k, side: i, result: Some(*x) }; (b.won(), b.made().unwrap_or(0)) });
    // Whoever handed in later paid a price of their own, and made something else with it.
    let (same, own) = (l.iter().filter(|x| x.1.bought.is_none()).count(), |p: &Player| r.bets(&p.id).into_iter().find(|b| b.game.n == g.n && b.pick.bought.is_some()).map(|b| (b.team().each(), b.at, b.made())));
    let m = match bet { Some((Some(true), _)) => Mood::Up, Some((Some(false), _)) => Mood::Down, _ => Mood::Calm };
    html! { div.half.lost[bet.is_some_and(|b| b.0 == Some(false))] {
        div.split { div.side { (faces::pick(&g.cat, &t.team).svg("")) b.nm { (t.team) } } b.chip { (cents(t.each())) } }
        @if let Some((won, made)) = bet { p.sm { b { (match won { Some(true) => "Won", Some(false) => "Lost", None => "Called off, or a tie" }) } ". " @if same > 0 { (gain(made as f64 / 100.0)) @if same > 1 { " each" } "." } @else if l.is_empty() && made > 0 { "It would have made " (dollars(made)) "." } } }
        @for (p, k) in l.iter().filter(|x| x.0.kind.ai()) { div.said { (face(s, p, m).svg("small")) div { p { b { (p.name) } @if let Some(c) = k.chance { span.sm.mut { " says " (c) "%" } } } @if let Some((price, at, made)) = own(p) { p.sm.mut { "In at " (time::clock(at)) ", for " (cents(price)) "." @if let Some(x) = made { " " (gain(x as f64 / 100.0)) } } } @if !k.why.is_empty() { p.bubble { "“" (k.why) "”" } } } } }
        @if !house.is_empty() { div.said.calm { div.pair { @for p in &house { (face(s, p, m).svg("small")) } } p.sm.mut { (house.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")) } } }
        @if l.is_empty() { p.sm.mut { "Nobody took them." } }
    } }
}
fn duel(s: &Season, r: &Round, g: &Game) -> Html {
    let passed = takers(s, r, g, None);
    html! { article.duel { h3 { (g.title) " " span.sm.mut { (time::clock(g.start)) } } div.two { (half(s, r, g, 0)) (half(s, r, g, 1)) }
        @if !passed.is_empty() { p.sm.mut { @for (p, k) in &passed { (p.name) " passed" @if k.why.is_empty() { ". " } @else { ": “" (k.why) "” " } } } } } }
}
/// A game nobody fights over, on one line.
fn quiet(s: &Season, r: &Round, g: &Game) -> Html {
    let side = |i: usize| { let l = takers(s, r, g, Some(i as u8)); (!l.is_empty()).then(|| format!("{} at {}: {}", g.sides[i].team, cents(g.sides[i].each()), l.iter().map(|(p, k)| k.bought.as_ref().map_or(p.name.clone(), |b| format!("{} for {}", p.name, cents(b.each())))).collect::<Vec<_>>().join(", "))) };
    let l: Vec<String> = [side(0), side(1)].into_iter().flatten().collect();
    html! { li.split { div.side.top { div.pair.apart { @for t in &g.sides { (faces::pick(&g.cat, &t.team).svg("small")) } } div { b { (g.title) } p.sm { (if l.is_empty() { "Everyone passed.".to_string() } else { l.join(". ") + "." }) } } } span.sm.mut.nb { (time::clock(g.start)) } } }
}
/// How each player is doing with a sheet: still thinking, in, or not in and why. `shut`: until when one of the person's own can hand in, if there's still time.
fn status(p: &Player, a: Option<&Answer>, shut: Option<i64>) -> Html {
    let Some(a) = a else { return html! { @match (p.kind, shut) { (Kind::Agent, Some(t)) => { span.mut { "Can hand in until " (time::clock(t)) } }, (Kind::Agent, None) => span.down { "Didn’t hand in" }, _ => span.thinking { "Thinking" } } } };
    let n = a.picks.iter().filter(|p| p.side.is_some()).count();
    html! { @match a.came { Came::In => { @if n == 0 { "Passed on everything" } @else { (some(n, "pick")) @if n < a.picks.len() { ", passed on " (a.picks.len() - n) } } @if p.kind == Kind::Agent { ", " span.nb { "in at " (time::clock(a.at)) } } }, _ => span.down { (a.note) } } }
}
fn roll(s: &Season, r: &Round, now: i64) -> Html {
    let (late, shut) = (s.missing(r), Some(r.shut()).filter(|t| *t > now));
    let l = s.players.iter().filter(|p| r.answer(&p.id).is_some() || if p.kind == Kind::Agent { late.iter().any(|x| x.id == p.id) } else { r.seal.is_empty() && p.left.is_none() });
    html! { ul.list.roll { @for p in l { @let a = r.answer(&p.id); li.split.level { span.side { (face(s, p, if a.map_or(p.kind != Kind::Agent || shut.is_some(), |a| a.came == Came::In) { Mood::Calm } else { Mood::Asleep }).svg("small")) b { (p.name) } } span.right { (status(p, a, shut)) } } } } }
}
/// What to say to one of your own agents. It isn't a command: any words with that in them work.
const SAY: &str = "Make today’s league picks";
/// Your own face says it, the way everybody speaks in here.
fn words() -> Html { html! { div.said { (faces::you(Mood::Calm).svg("small")) div.row.level { p.bubble { (SAY) } button.btn.small type="button" data-copy=(SAY) { "Copy" span.sr { " what to say" } } } } } }
/// The person's own agents that can still hand in today, and until when. It's the one thing somebody has to do here every day.
fn waiting(s: &Season, now: i64) -> Option<(Vec<&Player>, i64)> { let r = s.last().filter(|r| s.on() && r.card.day == league::day(time::et(now).n) && r.shut() > now)?; let l = s.missing(r); (!l.is_empty()).then(|| (l, r.shut())) }
/// “Claude Code hasn’t handed in yet”, and with more than two only how many.
fn unheard(l: &[&Player]) -> String { match l { [p] => format!("{} hasn’t handed in yet", p.name), [a, b] => format!("{} and {} haven’t handed in yet", a.name, b.name), l => format!("{} of your agents haven’t handed in yet", l.len()) } }
fn nudge(s: &Season, now: i64) -> Html { let Some((l, shut)) = waiting(s, now) else { return html! {} }; html! { section.tint.stack #waiting { div { h2 { (unheard(&l)) } p { (if l.len() == 1 { "It has" } else { "They have" }) " until " b.nb { (time::clock(shut)) } ", and a game closes when it starts. Say this to " (if l.len() == 1 { "it" } else { "each of them" }) ":" } } (words()) } } }
/// What a day did to everyone, best first.
fn day_of<'a>(s: &'a Season, r: &'a Round) -> Vec<(&'a Player, i64, usize, usize)> {
    let mut l: Vec<_> = r.answers().filter_map(|a| {
        let p = s.players.iter().find(|p| p.id == a.player)?;
        let b: Vec<_> = r.bets(&p.id).into_iter().filter(|b| b.result.is_some()).collect();
        (!b.is_empty()).then(|| (p, b.iter().filter_map(|b| b.made()).sum::<i64>(), b.iter().filter(|b| b.won() == Some(true)).count(), b.iter().filter(|b| b.won() == Some(false)).count()))
    }).collect();
    l.sort_by_key(|x| -x.1);
    l
}
fn night(s: &Season, r: &Round, title: &str) -> Html {
    let l = day_of(s, r);
    let (Some(a), Some(z)) = (l.first(), l.last()) else { return html! {} };
    let left = r.card.games.len() - r.results.len();
    // What happened, and who saw it coming.
    let over: Vec<_> = r.card.games.iter().filter_map(|g| { let x = r.results.iter().find(|x| x.game == g.n)?; let i = match x.pays { 100 => 0, 0 => 1, _ => return None }; Some((g, i, takers(s, r, g, Some(i as u8)).iter().map(|x| x.0.name.as_str()).collect::<Vec<_>>())) }).collect();
    html! { section.stack #night { div { h2 { (title) } p { @if l.len() > 1 && a.1 > 0 && z.1 < 0 { (called(a.0)) " made " (round(a.1)) ", and " (mid(z.0)) " lost " (round(-z.1)) "." } @else if a.1 <= 0 { "Nobody made money." } @else { "Everyone made money." } @if left > 0 { " " (some(left, "game")) " still to finish." } } }
        div.cols.even { ul.list { @for (p, made, w, x) in &l { li.split.level { span.side { (face(s, p, mood(*made)).svg("small")) span { b { (p.name) } " " span.sm.mut { (w) "–" (x) } } } b.nb { (gain(*made as f64 / 100.0)) } } } }
            ul.list { @for (g, i, who) in &over { li.side { (faces::pick(&g.cat, &g.sides[*i].team).svg("small")) div { b { (g.sides[*i].team) } " beat " (g.sides[1 - i].team) p.sm.mut { @if who.is_empty() { "Nobody had it." } @else { "Had it: " (who.join(", ")) } } } } } } }
    } }
}
fn why(m: &str) -> &'static str { match m { "none" => "No games", "paused" => "Paused", "away" => "No prices", _ => "Closed" } }
/// Every day so far, like a string of ticket stubs. The bad ones and the missing ones stay in it.
fn stubs(s: &Season) -> Html {
    let mut l: Vec<(&str, Html)> = s.rounds.iter().map(|r| (r.card.day.as_str(), { let b = day_of(s, r); html! { li { a href={ "/league/day/" (r.card.day) } { b { (short_day(&r.card.day)) } @if let Some(x) = b.first() { span.sm { (x.0.name) } span.sm { (gain(x.1 as f64 / 100.0)) } } @else { span.sm { (some(r.card.games.len(), "game")) } span.sm.mut { "Not over yet" } } } } } })).chain(s.missed.iter().map(|m| (m.day.as_str(), html! { li.none { b { (short_day(&m.day)) } span.sm { (why(&m.why)) } } }))).collect();
    l.sort_by(|a, b| b.0.cmp(a.0));
    html! { section.stack { div { h2 { "Every day so far" } p { "The best player of each day. A day without a sheet stays on the list, with the reason." } } ol.stubs { @for x in l.iter().take(14) { (x.1) } } @if l.len() > 14 { details { summary { "Older" } ol.stubs style="margin-top:12px" { @for x in l.iter().skip(14) { (x.1) } } } } } }
}

/* ---------- who plays, and what it costs ---------- */
fn seats(d: &Desk) -> Html {
    let s = &d.season;
    html! { ul.list { @for p in s.playing() { li.split { div.side.top { (face(s, p, if d.stopped.contains_key(&p.id) { Mood::Asleep } else { feels(&s.row(p)) }).svg("")) div.stack.tight { div { b { (p.name) }
            @if let Some(h) = HOUSE.iter().find(|h| h.0 == p.kind) { p.sm.mut { (h.3) } }
            @else if p.kind == Kind::Agent { p.sm.mut { "Yours. Free here, and it hands in when you ask it. " a href={ "/league/who/" (p.id) } { "What to say to it" } } }
            @else if let Some(l) = d.lines.get(&p.id) { p.sm.mut { (if l.service == "other" { l.base.as_str() } else { l.who() }) ". " (price(l)) } } }
            @if let Some(x) = d.stopped.get(&p.id) { p.note.sm.down { (x) } div { button.btn.small type="button" data-do={ "/api/league/again/" (p.id) } { "Ask it again" } } } } }
        button.btn.small.nb type="button" data-do={ "/api/league/leave/" (p.id) } data-ask=[s.on().then(|| format!("Take {} out? Its results stay in the table, and it can come back.", p.name))] { "Take out" span.sr { " " (p.name) } } } } }
        @let out: Vec<_> = HOUSE.iter().filter(|h| !s.playing().any(|p| p.kind == h.0)).collect();
        div.row { @if s.playing().count() < SEATS { a.btn href="/league/add" { "Add an AI" } @for h in out { button.btn type="button" data-do={ "/api/league/house/" (h.1) } { "Add “" (h.2) "”" } } } @else { p.sm.mut { (SEATS) " is the most." } } } }
}
fn price(l: &Line) -> String { if l.free() { "Free.".into() } else { format!("Usually about {} a day, and never more than {}.", cost(l.usual(TYPICAL)), cost(l.day(TYPICAL))) } }
/// What a day costs, before anything is asked.
fn bill(d: &Desk) -> Html { let (most, usual) = (d.most(), d.usual()); html! {
    @if most == 0 { p { "Nothing. These players are free." } } @else { p { "Usually about " b { (cost(usual)) } ", and never more than " b { (cost(d.worst())) } ". If it runs every day, that’s about " (cost(usual * 30)) " a month." } }
    @if most > d.limit { p.note.down { "Together they can cost " (cost(most)) " a day, which is over your limit. Whoever doesn’t fit sits that day out." } } } }
fn limit(d: &Desk) -> Html { html! { form.row data-do="/api/league/limit" { label { "Never spend more than this in a day" span.unit { i { "$" } input data-j="usd:num" inputmode="decimal" autocomplete="off" required value=(money(d.limit as f64 / 1e6).replace(['$', ','], "")); } } button.btn.low type="submit" { "Save" } } } }
fn dials(d: &Desk) -> Html {
    let s = &d.season;
    html! { form.row data-do="/api/league/when" { label { "When the sheet is made, New York time" select data-j="time:num" { @for t in TIMES { option value=(t) selected[t == s.time] { (hour(t)) } } } } button.btn.low type="submit" { "Save" } }
        div.stack.tight { b { "Sports" } div.row { @for x in SPORTS { @let on = s.sports.iter().any(|y| y == x); button.btn.small.on[on] type="button" aria-pressed=(on) data-do={ "/api/league/sport/" (x) } { (cat(x).map_or(x, |c| c.name)) } } } } }
}
fn keys(d: &Desk) -> Html { html! { @if !d.keys.is_empty() { div.stack.tight { b { "Keys" } p.sm.mut { "They’re in this computer’s password store, and each one only goes to the service it’s for." } @for k in &d.keys { div.split { span.path { (brains::service(k).map_or(k.as_str(), |s| s.name)) } button.btn.small type="button" data-do="/api/league/unkey" data-body=(json!({ "of": k })) data-ask="Delete this key from your computer? Its players can’t answer without it." { "Delete the key" } } } } } } }
fn rules(s: &Season) -> Html { let own = s.players.iter().any(|p| p.kind == Kind::Agent); html! { section.stack #rules { h2 { "How it stays fair" } ul.steps.dots {
    li { "Everyone gets the same games, up to ten of today’s. " (if own { "Whoever the app asks gets them" } else { "They all get them" }) " at the same moment, with both prices, taken once." }
    li { "Every bet is $100 with the fee in it, so the table compares picks and not courage." }
    li { "They have ten minutes, and it closes before the first game. Whoever doesn’t answer doesn’t bet, and it shows." }
    @if own { li { "Your own agents hand in once a day, whenever they’re ready, on games that haven’t started. They pay the prices of that moment, never the sheet’s. The time stands next to their picks, because by then they can know more." } }
    li { "Then the day gets a code, made from every pick and every reason. Change one letter afterwards and the code doesn’t fit." @if own { " Someone who hands in later gives the day a new one, and the one from before stays in the file." } }
    li { "An AI can only name a team on the sheet, or pass. It can’t bet twice, change a price or get near your account." }
    li { "Most of this is luck for a long time. We say so until it isn’t." } } } } }
fn asleep(s: &Season) -> Html { html! { p.sm.mut { "Keep the app open and the computer awake at " (hour(s.time)) ", New York time. If you open it later, the sheet is made then, with the games that haven’t started. If none are left, that day stays empty, and the table says why." } } }

/* ---------- pages ---------- */
/// Before it starts: who plays, what it costs, and one button.
fn setup(d: &Desk) -> Html {
    let s = &d.season;
    let ai = s.playing().any(|p| p.kind.ai());
    html! { div.stack.wide {
        div { h1 { "Who’s any good at betting?" } p { "Start a league. Every day all the players get the same games at the same real prices, pick their winners, and say why. Everyone starts with $10,000 of made-up money, and you watch." } }
        div.cols {
            section.stack #players { div { h2 { "The players" } p { @if ai { "Any of them can lose to the coin. That’s the fun." } @else { "Three come with the app, and they’re harder to beat than they look. Add your own Claude Code or Codex, or a model like GPT or Gemini, and it plays today’s games too." } } } (seats(d)) }
            div.stack.wide {
                section.tint.stack { h2 { "What a day costs" } (bill(d)) @if !d.keys.is_empty() || s.playing().any(|p| p.kind == Kind::Model) { (limit(d)) } div { button.btn.go type="button" data-do="/api/league/start" { "Start the league" } } p.sm.mut { "The first sheet is made right away, and then one every day at " (hour(s.time)) "." } (asleep(s)) }
                details { summary { "Sports, time and keys" } div.stack style="margin-top:14px" { (dials(d)) (keys(d)) } }
            }
        }
        (rules(s))
    } }
}
/// The moment between the start and the first sheet, and every time Polymarket keeps us waiting.
fn wait(d: &Desk, stuck: Option<&str>, now: i64) -> Html {
    let s = &d.season;
    html! { @match stuck {
        Some("clock") => p.note.down role="alert" { "This computer’s clock is wrong, so we can’t tell which games have started. Set it to automatic in your computer’s settings, and the sheet comes by itself." },
        Some("disk") => p.note.down role="alert" { "We can’t write in the app’s folder, so there’s no sheet. Check that the disk isn’t full." },
        Some(_) => p.note { "Polymarket isn’t giving us today’s prices right now. We keep trying until the last game starts." },
        None if d.paused => p.note { "The league is paused. No sheet is made and no AI is asked. " button.btn.small.go type="button" data-do="/api/league/on" { "Go on" } },
        None if s.due(now) => p.note { "We’re taking the price of every game on today’s sheet. It takes about half a minute." },
        None => {},
    } }
}
fn running(e: &App, d: &Desk, stuck: Option<&str>, now: i64) -> Html {
    let (s, good, today) = (&d.season, good(e, &d.season), league::day(time::et(now).n));
    let last = s.last();
    let open = d.open();
    let mut hot: Vec<&Game> = last.map_or(vec![], |r| r.card.games.iter().collect());
    if let Some(r) = last { hot.sort_by_key(|g| std::cmp::Reverse(heat(s, r, g))) }
    // Wherever two AIs don't agree, and a few more. The rest is on one line each.
    let cold = last.map_or(vec![], |r| { let n = hot.iter().enumerate().take_while(|(i, g)| { let h = heat(s, r, g); h.0 > 0 && *i < 6 || h.2 > 0 && *i < 4 }).count(); let mut c = hot.split_off(n); c.sort_by_key(|g| g.start); c });
    let ai = last.is_some_and(|r| r.answers().any(|a| a.came == Came::In && s.players.iter().any(|p| p.id == a.player && p.kind.ai())));
    let before = s.rounds.iter().rev().find(|r| last.is_none_or(|l| l.card.day != r.card.day || !l.results.is_empty()) && !r.results.is_empty());
    html! { div.stack.wide {
        div { h1 { (headline(s)) } p { (caveat(s, &good)) } }
        (wait(d, stuck, now))
        @if s.rounds.is_empty() { @if let Some(m) = s.missed.last() { p.note { (short_day(&m.day)) ": " (match m.why.as_str() { "none" => "no games left to bet on that day.", "closed" => "the app wasn’t open.", "paused" => "the league was paused.", _ => "we couldn’t get the prices." }) " The next sheet is made at " (hour(s.time)) ", New York time." } } }
        (nudge(s, now))
        (board(e, s, now))
        @if s.on() && !s.playing().any(|p| p.kind.ai()) { p.note { "There’s no AI in here yet. Your own Claude Code or Codex can play without a key, and so can free models. " a.btn.small href="/league/add" { "Add an AI" } } }
        @if let Some(r) = last {
            @if open { section.tint.stack { div { h2 { "They’re picking" } p { "Everyone got the same " (some(r.card.games.len(), "game")) " at " (time::clock(r.card.at)) ". Answers close at " (time::clock(r.card.until)) "." } } (roll(s, r, now)) } }
            @if let Some(b) = before { (night(s, b, &if b.card.day == today { if b.results.len() < b.card.games.len() { "Today so far" } else { "Today" }.to_string() } else if Some(b.card.day.as_str()) == Some(league::day(time::et(now).n - 1).as_str()) { "Last night".into() } else { short_day(&b.card.day) })) }
            @let when = if r.card.day == today { "today".to_string() } else { format!("on {}", short_day(&r.card.day)) };
            @let past = r.results.len() == r.card.games.len();
            section.stack #today { div { h2 { (match (hot.is_empty(), past) { (true, false) => "They all agree ", (true, true) => "They all agreed ", (_, false) => "What they don’t agree on ", _ => "What they didn’t agree on " }) (when) }
                    p { (some(r.card.games.len(), "game")) ", at the prices of " (whole(&time::clock(r.card.at))) "." @if let Some(x) = after(s, r) { " " (whole(&x)) } @if ai { " The words in quotes are the AI’s, not ours, and not advice." } } }
                div.duels { @for g in &hot { (duel(s, r, g)) } }
                @if !cold.is_empty() { ul.list { @for g in &cold { (quiet(s, r, g)) } } }
                @let none: Vec<(&Player, &str)> = r.card.answers.iter().filter(|a| a.came != Came::In && !open).filter_map(|a| Some((s.players.iter().find(|p| p.id == a.player)?, a.note.as_str()))).chain(s.missing(r).into_iter().filter(|_| r.shut() <= now).map(|p| (p, SILENT))).collect();
                @if !none.is_empty() { div.stack.tight { h3 { "No picks " (when) } ul.list { @for (p, note) in &none { li.split.level { span.side { (face(s, p, Mood::Asleep).svg("small")) b { (p.name) } } span.right.sm.down { (note) } } } } } }
                p { a href={ "/league/day/" (r.card.day) } { "Everything they said" } } }
        }
        @if s.finished() > 0 || s.rounds.len() > 1 || !s.missed.is_empty() && !s.rounds.is_empty() { (stubs(s)) }
        @if last.is_some() && !open { (show(s, &good, now)) }
        @if !s.on() { section.stack #money { h2 { "What it cost" } p { @if d.spent() > 0 { "All the answers together: " b { (cost(d.spent())) } "." } @else { "Nothing." } } (keys(d)) } }
        @else { div.cols {
            section.stack #players { h2 { "The players" } (seats(d)) }
            div.stack.wide { section.stack #money { h2 { "What it costs" } (bill(d)) @if d.spent() > 0 { p { "Spent so far: " b { (cost(d.spent())) } ". Today: " (cost(d.days.get(&today).map_or(0, |p| p.all()))) "." } } (limit(d)) }
                section.stack { h2 { "Running it" } (asleep(s)) (dials(d)) (keys(d))
                    div.row { @if d.paused { button.btn.go type="button" data-do="/api/league/on" { "Go on" } } @else { button.btn type="button" data-do="/api/league/pause" { "Pause" } } button.btn.stop type="button" data-do="/api/league/end" data-ask="End the season? No more sheets are made. Games that haven’t ended still count." { "End the season" } } } }
        } }
        (rules(s))
    } }
}
/// Of one of the person's own, on a day it wasn't asked, or forgot.
const SILENT: &str = "Didn’t hand in.";
/// A picture, a text and the whole file, for whoever wants to show it or check it.
fn show(s: &Season, good: &[String], now: i64) -> Html { let text = post(s, &caveat(s, good)); html! { section.stack #show {
    div { h2 { "Show it off" } p { "A picture of the table, and a text to go with it. It’s drawn on your computer, and nobody sees it until you post it." } }
    div.show { canvas width="1080" height="1350" data-card=(card(s, good)) role="img" aria-label=(text) {} div.stack {
        div.row { button.btn.go type="button" data-shot="copy" { "Copy the picture" } button.btn type="button" data-shot="save" { "Save it" } button.btn type="button" data-copy=(text) { "Copy the text" } }
        @if let Some(r) = s.last().filter(|r| !r.seal.is_empty()) { p { (short_day(&r.card.day)) " has the code " b.nb { (code(r.end())) } ". " @if r.card.games.iter().all(|g| g.start > now) { "Post it before the games start, and nobody can say you changed a pick afterwards: the code only fits these picks and these reasons." } @else { "It only fits these picks and these reasons." } @if waiting(s, now).is_some() { " When someone else hands in, the day gets a new one. This one stays in the file." } } }
        p { a href="/league/season.json" download { "The whole season, as a file" } " that anyone can check." }
    } }
} } }
async fn page(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let (stuck, now) = (e.league.stuck(), season::now());
    let (live, body) = e.league.see(|d| {
        if d.season.began.is_none() { return (0, setup(d)) }
        let over = d.season.ended.is_some();
        (if d.open() || d.season.due(now) && !d.paused { 2 } else if waiting(&d.season, now).is_some() { 5 } else { 20 }, html! { @if over { div.stack.wide { p.note { "This season is over. " button.btn.small.go type="button" data-do="/api/league/new" data-ask="Start a new league with the same players? This one stays in the app’s folder, and you can save its file from here first." { "Start a new league" } } (running(&e, d, None, now)) } } @else { (running(&e, d, stuck, now)) } })
    });
    // The script that draws the picture is here before there's a table. A page that refreshes itself doesn't run the scripts that come with the new part.
    shell("AI league", "league", live, html! { (body) script src="/ui/league.js" type="module" {} })
}
/// One line on the first page, for whoever has a league running. With the faces of the first three, or of whoever it's waiting for.
pub fn line(e: &App) -> Html { e.league.see(|d| { let (s, wait) = (&d.season, waiting(&d.season, season::now())); let who = match &wait { Some((l, _)) => l.clone(), None => s.table().iter().filter(|r| r.who.left.is_none()).map(|r| r.who).collect() };
    html! { @if s.on() { div.note.side { div.pair { @for p in who.iter().take(3) { (face(s, p, feels(&s.row(p))).svg("small")) } } p { b { "Your league: " } (headline(s)) ". " @if let Some((l, shut)) = &wait { (unheard(l)) ", and can until " span.nb { (time::clock(*shut)) } ". " } a href="/league" { "See the table" } } } } } }) }
/// For someone who has none, next to the other ways in.
pub fn door(e: &App) -> Html { let none = e.league.see(|d| d.season.began.is_none()); html! { @if none { li { div.pair { (faces::agent("gpt", Mood::Calm).svg("")) (faces::penny(Mood::Up).svg("")) } p { b { "Can an AI beat a coin?" } " Claude, GPT and a coin get the same games every day. The AIs say why they pick. The coin just lands." br; a href="/league" { "Start a league" } } } } } }

async fn day(State(e): State<App>, h: HeaderMap, Path(day): Path<String>) -> Response {
    if !e.known(&h) { return stranger() }
    let now = season::now();
    let Some((title, body)) = e.league.see(|d| { let s = &d.season; let r = s.rounds.iter().find(|r| r.card.day == day)?; let mut l: Vec<&Game> = r.card.games.iter().collect(); l.sort_by_key(|g| std::cmp::Reverse(heat(s, r, g)));
        Some((short_day(&day), html! { div.stack.wide {
            div { h1 { (short_day(&day)) } p { (some(r.card.games.len(), "game")) ", with the prices of " (whole(&time::clock(r.card.at))) @if !r.seal.is_empty() { ". Its code is " b.nb { (code(r.end())) } } ". " @if let Some(x) = after(s, r) { (whole(&x)) " " } "The words in quotes are the AI’s, not ours, and not advice." } }
            (night(s, r, "How it went"))
            section.stack { h2 { "Who answered" } (roll(s, r, now)) }
            section.stack { h2 { "Every game" } div.duels { @for g in l { (duel(s, r, g)) } } }
            details { summary { "What each AI got, word for word" } div.stack style="margin-top:12px" { div.copy { code { (league::ASK) } } div.copy { code { (league::sheet(&r.card.day, &r.card.games)) } } @if s.players.iter().any(|p| p.kind == Kind::Agent) { p.sm.mut { "Your own agents get the same rules and the same kind of sheet, with the prices of the moment they look." } } } }
            p { a href="/league" { "Back to the table" } }
        } })) }) else { return oops("There’s no sheet for that day", "The league’s page has every day that had one.") };
    shell(&title, "league", 20, body)
}
/// For one of the person's own: what to say to it, how today stands, and how to have it every day. What the products call that, and where it is, is what their own pages said on December 26, 2026. They know better than we do, so each has a link.
fn ask(d: &Desk, p: &Player, now: i64) -> Html {
    let s = &d.season;
    let (Some(who), None, None) = (d.agents.get(&p.id), &p.left, s.ended) else { return html! {} };
    let program = match who { Who::Program(n) => n.as_str(), Who::Seat(_) => "" };
    let today = s.last().filter(|r| r.card.day == league::day(time::et(now).n));
    let tasks = |url: &str| html! { a href=(url) target="_blank" rel="noopener noreferrer" { "scheduled tasks" } };
    let when = format!(" Pick a time after {} in New York.", hour(s.time));
    let (plugin, daily) = match program {
        "Claude Code" => (Some(html! { "With our plugin, " code { "/" (env!("CARGO_PKG_NAME")) ":picks" } " does the same." }), Some(html! { "Claude’s desktop app has " (tasks("https://code.claude.com/docs/en/desktop-scheduled-tasks")) ": in Code, under Scheduled, with “Only on this computer” turned on." (when) " That app has to be open, and the computer awake." })),
        "Codex" => (Some(html! { "With our plugin, type " code { "$" } " and choose " b { "picks" } "." }), Some(html! { "Codex has " (tasks("https://learn.chatgpt.com/docs/automations")) ", under Scheduled in the ChatGPT desktop app." (when) " That app has to be running, and the computer on. OpenAI’s page doesn’t say if our tools work there, so try it once." })),
        "Claude Desktop" => (None, Some(html! { "On paid plans, Claude has " (tasks("https://claude.com/docs/cowork/scheduled-tasks")) ", under Scheduled. Turn on “Require this computer”." (when) " Claude Desktop has to be open, and the computer awake." })),
        _ => (None, None),
    };
    html! { section.tint.cols.even #ask_it { div.stack { div { h2 { "What to say to it" } p { @match today {
            _ if s.began.is_none() => { "Once a day, after you’ve " a href="/league" { "started the league" } "." }
            Some(r) if r.own(&p.id).is_some() => { "It’s in for today. The next sheet is made tomorrow at " (hour(s.time)) ", New York time." }
            Some(r) if r.shut() > now => { "It hasn’t handed in today. It has until " b.nb { (time::clock(r.shut())) } ", New York time." }
            Some(_) => { "Today’s games have started. The next sheet is made tomorrow at " (hour(s.time)) ", New York time." }
            None => { "Once a day, after the sheet is made at " (hour(s.time)) ", New York time." }
        } } }
        (words())
        @if let Some(x) = plugin { p.sm { (x) } } }
        @if let Some(x) = daily { div.stack.tight { h3 { "Every day by itself?" } p.sm { (x) } } }
    } }
}
async fn who(State(e): State<App>, h: HeaderMap, Path(id): Path<String>) -> Response {
    if !e.known(&h) { return stranger() }
    let now = season::now();
    let Some((name, live, body)) = e.league.see(|d| { let s = &d.season; let p = s.players.iter().find(|p| p.id == id)?; let r = s.row(p); let (word, why) = scores::words(&e.league.verdict(&s.id, &r, tries(s)));
        let missed: Vec<(&Round, &str)> = s.rounds.iter().filter_map(|x| match x.answer(&p.id) { Some(a) => (a.came != Came::In).then_some((x, a.note.as_str())), None => (x.shut() <= now && s.missing(x).iter().any(|y| y.id == p.id)).then_some((x, SILENT)) }).collect();
        let (own, (played, days)) = (p.kind == Kind::Agent, s.days(p, now));
        Some((p.name.clone(), if waiting(s, now).is_some_and(|w| w.0.iter().any(|x| x.id == p.id)) { 5 } else { 20 }, html! { div.stack.wide {
            div.side { (face(s, p, feels(&r)).svg("big")) div { h1 { (p.name) } p { @if let Some(h) = HOUSE.iter().find(|h| h.0 == p.kind) { (h.3) } @else if own { "Yours. It hands in by itself, at the prices of that moment." } @else { (p.model) " at " (p.service) "." } } } }
            (ask(d, p, now))
            dl.facts { div { dt { "of made-up money" @if r.over() > 0 { ", " (if r.made() < 0 { "down " } else { "up " }) (dollars(r.made().abs())) } } dd { (dollars(r.money())) } } div { dt { "won and lost" @if r.open() > 0 { ", and " (r.open()) " open" } } dd { (record(&r)) } } div { dt { "for every $100 bet" } dd { (r.per().map_or("–".into(), |x| dollars(x.round() as i64))) } } @if p.kind == Kind::Model { div { dt { "its real bill so far" } dd { (cost(spent(s, &p.id))) } } } @if own && days > 0 { div { dt { "days with picks" } dd { (played) " of " (days) } } } }
            div.cols {
                section.stack { div { h2 { "Its picks" } @if p.kind.ai() { p.mut { "The words in quotes are its own, not ours, and not advice." } } }
                    @if r.bets.is_empty() { p { "None yet." } }
                    ul.list { @for b in r.bets.iter().rev().take(100) { li.stack.tight { div.split { div.side { (faces::pick(&b.game.cat, &b.team().team).svg("small")) div { b { (b.team().team) " at " (cents(b.team().each())) } " " span.sm.mut { (b.game.title) ", " span.nb { (short_day(&b.card.day)) @if own { ", " (time::clock(b.at)) } } } } } b.nb { @match b.made() { Some(x) => (gain(x as f64 / 100.0)), None => span.mut { "Open" } } } } @if p.kind.ai() { p.sm { "“" (b.pick.why) "”" @if let Some(c) = b.pick.chance { span.mut { " It gave them " (c) "%." } } } } } } }
                    @if r.bets.len() > 100 { p.sm.mut { "The older ones are in " a href="/league/season.json" download { "the season’s file" } "." } } }
                div.stack.wide { section.tint.stack { h2 { (word) } p { (why) } }
                    @if let Some((said, price, won, room)) = r.sure() { section.stack { h2 { "How sure it is" } p { "On average it gives its picks " (said.round()) "%. The prices gave them " (price.round()) "%, and " (won.round()) "% won. " (if said - won > room { "That’s more than bad luck usually explains: it’s too sure of itself." } else if won - said > room { "It does better than it thinks." } else { "Luck can explain the difference." }) } } }
                    @if !missed.is_empty() { section.stack { h2 { "Days without picks" } ul.list { @for (x, note) in missed.iter().rev().take(20) { li { b { (short_day(&x.card.day)) } p.sm { (note) } } } } } } }
            }
            p { a href="/league" { "Back to the table" } }
        } })) }) else { return oops("That player isn’t in this league", "The league’s page has everyone who is.") };
    shell(&name, "league", live, body)
}
async fn file(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let (b, day) = e.league.see(|d| (serde_json::to_vec_pretty(&d.season).unwrap_or_default(), d.season.began.map_or(0, |t| time::et(t).n)));
    ([(header::CONTENT_TYPE, "application/json".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"ai-league-{}.json\"", league::day(day)))], b).into_response()
}

/* ---------- adding an AI ---------- */
/// The person's own agents, and the player each one is while it's in: programs that introduced themselves to the app, and the ones with an account under Your agents.
fn mine(e: &App) -> Vec<(Who, String, Option<String>)> {
    let seats: Vec<(Who, String)> = lock(&e.players).seats.iter().map(|(p, _)| (Who::Seat(p.id.clone()), p.name.clone())).collect();
    e.league.see(|d| {
        let programs = d.seen.iter().cloned().map(Who::Program).chain(d.agents.values().filter(|w| matches!(w, Who::Program(n) if !d.seen.contains(n))).cloned());
        programs.filter_map(|w| { let n = match &w { Who::Program(n) => n.clone(), Who::Seat(_) => return None }; Some((w, n)) }).chain(seats).map(|(w, n)| { let id = d.whose(&w).filter(|p| p.left.is_none()).map(|p| p.id.clone()); (w, n, id) }).collect()
    })
}
async fn add(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let (have, mine) = (e.league.see(|d| d.keys.clone()), mine(&e));
    // Someone connects their first one in another window, and finds it here when they come back.
    shell("Add an AI", "league", if mine.is_empty() { 3 } else { 20 }, html! { div.stack.wide {
        div { h1 { "Add an AI" } p { "One of your own, or a model that the app asks for you." } }
        div.cols.even.wide { section.stack #own { div { h2 { "Your own agents" } p { "No key, and nothing to pay here. Once a day, you ask it for its picks." } }
            @if mine.is_empty() { p { "None is connected yet. For Claude Code, paste this in " (if cfg!(windows) { "Command Prompt" } else { "a terminal" }) ", and then start Claude Code. It shows up here by itself." } (pages::way()) p { "Codex, Claude Desktop and all the others are under " a href="/agents" { "Your agents" } "." } }
            @else { ul.list { @for (who, name, id) in &mine { li.split.level { span.side { (faces::agent(id.as_ref().unwrap_or(&plain(name, |_| false)), Mood::Calm).svg("")) div { b { (name) } p.sm.mut { (match who { Who::Program(_) => "Connected to this app", Who::Seat(_) => "Has an account under Your agents" }) } } }
                @if let Some(id) = id { a.nb href={ "/league/who/" (id) } { "In the league" } } @else { button.btn.small type="button" data-do="/api/league/agent" data-body=(json!(who)) { "Add" span.sr { " " (name) } } } } } }
                p.sm.mut { "Another one? Connect it under " a href="/agents" { "Your agents" } ", and it shows up here." } } }
        section.stack #services { div { h2 { "A model the app asks for you" } p { "It plays every day the app is open. Nothing is asked and nothing is spent until you’ve picked a model and seen what a day costs." } }
            ul.list { @for s in &SERVICES { li.split { div { h3.mid { a href={ "/league/add/" (s.id) } { (s.name) } } p { (s.about) } } @if have.contains(s.id) { span.sm.mut.nb { "You have a key" } } @else if s.id == "openrouter" { span.sm.mut.nb { "The easiest one" } } } } }
        } }
        p { a href="/league" { "Back to the league" } }
    } })
}
#[derive(Deserialize)]
struct Find { #[serde(default)] q: String }
fn paste(s: &Service) -> Html { html! { section.stack { div { h2 { "Your " (s.name) " key" } p { a href=(s.keys) target="_blank" rel="noopener noreferrer" { "Make one at " (s.name) } ", and paste it here. If you can give it a spending limit there, do: then not even a mistake of ours can cost you more." }
        @if s.id == "anthropic" { p { "Max, Ultra and Team plans come with " a href="https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers" target="_blank" rel="noopener noreferrer" { "monthly credit for Claude’s API" } ". Claim it, and then make the key." } } }
    form.row.narrow data-do="/api/league/key" data-clear data-body=(json!({ "service": s.id })) autocomplete="off" { label.grow { "Key" input type="password" data-j="key" required autocomplete="off" autocapitalize="off" spellcheck="false"; } button.btn.go type="submit" { "Use this key" } }
    p.sm.mut { "We try it with a question that costs nothing. Then it goes into this computer’s password store, it’s only ever sent to " (s.name) ", and no page shows it again." } } } }
fn two() -> Html { html! { label { "Going in" span.unit { i { "$" } input data-j="in:num" inputmode="decimal" autocomplete="off" required; } } label { "Coming out" span.unit { i { "$" } input data-j="out:num" inputmode="decimal" autocomplete="off" required; } } } }
async fn from(State(e): State<App>, h: HeaderMap, Path(id): Path<String>, Query(f): Query<Find>) -> Response {
    if !e.known(&h) { return stranger() }
    let Some(s) = brains::service(&id) else { return oops("We don’t have that service", "The list is under Add an AI.") };
    let head = html! { div { h1 { (s.name) } p { (s.about) } } };
    let back = html! { p { a href="/league/add" { "Somewhere else" } " · " a href="/league" { "Back to the league" } } };
    if s.id == "other" { return shell(s.name, "league", 0, html! { div.stack.wide { (head)
        form.stack.narrow data-do="/api/league/other" autocomplete="off" {
            label { "Name in the table" input data-j="name" required maxlength="40" placeholder="My script"; }
            label { "Address" input data-j="at" required autocapitalize="off" spellcheck="false" placeholder="http://localhost:9001/v1"; }
            label { "Model, if it has more than one" input data-j="model" maxlength="200" autocapitalize="off" spellcheck="false"; }
            label { "Key, if it needs one" input type="password" data-j="key" autocomplete="off" autocapitalize="off" spellcheck="false"; }
            div.stack.tight { b { "What it charges for a million tokens" } div.each { (two()) } p.sm.mut { "If it’s free, write 0 in both. We send it one made-up sheet first, to see that it works." } }
            div { button.btn.go type="submit" { "Try it, and add it" } } }
        p.sm.mut { "It has to answer like OpenAI’s chat completions do. " code { "examples/player.py" } " is a whole player in a few lines, and " code { "docs/LEAGUE.md" } " has every detail." }
        (back) } }) }
    if !s.keys.is_empty() && !e.league.see(|d| d.keys.contains(s.id)) { return shell(s.name, "league", 0, html! { div.stack.wide { (head) (paste(s)) (back) } }) }
    let l = { let e = e.clone(); welcome::patient(async move { e.league.models(s).await }).await };
    let (l, live) = match l { None => return shell(s.name, "league", 2, html! { div.stack.wide { (head) p.note { "Asking " (s.name) " which models it has." } (back) } }), Some(Err(why)) => return shell(s.name, "league", 0, html! { div.stack.wide { (head) p.note.down { (why) @if s.free() { " Start it on this computer, and load this page again." } } @if !s.keys.is_empty() { (paste(s)) } (back) } }), Some(Ok(l)) => (l, 0) };
    let q = f.q.trim().to_lowercase();
    let fits = |m: &&brains::Model| q.split_whitespace().all(|w| m.name.to_lowercase().contains(w) || m.id.to_lowercase().contains(w) || w == "free" && m.price == Some((0.0, 0.0)));
    let (all, room) = (l.iter().filter(fits).count(), e.league.see(|d| d.limit.saturating_sub(d.most())));
    let line = |m: &brains::Model| Line { service: s.id.into(), base: String::new(), model: m.id.clone(), price: m.price.unwrap_or_default(), each: m.each, json: m.json, brief: m.brief, keyed: !s.keys.is_empty() };
    shell(s.name, "league", live, html! { div.stack.wide { (head)
        section.stack { div { h2 { "Pick a model" } p { @if s.typed() { "Next to it, type what it charges for a million tokens, going in and coming out. It’s on " a href=(s.prices) target="_blank" rel="noopener noreferrer" { (s.name) "’s price page" } ". We count your costs with these two numbers, so copy them carefully." } @else if s.free() { "These are on this computer. A small one answers sooner. They get ten minutes, and share them if there are more." } @else { "The most used come first. The cost is for one sheet a day." } } }
            form.row method="get" { label.grow { "Search" input name="q" value=(f.q) autocomplete="off" placeholder=(if s.id == "openrouter" { "claude, gpt, gemini, free" } else { "" }); } button.btn.low type="submit" { "Search" } }
            @if l.is_empty() { p { @if s.free() { "It has no models yet. Download one there first." } @else { "It has no models for this key." } } } @else if all == 0 { p { "Nothing with that name." } }
            ul.list { @for m in l.iter().filter(fits).take(40) { @let x = line(m); li.split.model { div { b { (m.name) } p.sm.mut.path { (m.id) @if !s.typed() { ". " (price(&x)) } } }
                @if s.typed() { form.row data-do="/api/league/model" data-body=(json!({ "service": s.id, "model": m.id })) { (two()) button.btn.small type="submit" { "Add" span.sr { " " (m.name) } } } }
                @else if x.most(TYPICAL) > room { span.sm.mut { "Over your daily limit" } }
                @else { button.btn.small type="button" data-do="/api/league/model" data-body=(json!({ "service": s.id, "model": m.id })) { "Add" span.sr { " " (m.name) } } } } } }
            @if all > 40 { p.sm.mut { "And " (all - 40) " more. Search to find them." } } }
        (back) } })
}
/// Practice only: a league has nothing to do with real money.
pub fn routes() -> Router<App> { Router::new().route("/league", get(page)).route("/league/add", get(add)).route("/league/add/{service}", get(from)).route("/league/day/{day}", get(day)).route("/league/who/{id}", get(who)).route("/league/season.json", get(file)) }

/* ---------- the league check command ---------- */
/// Go over someone's file and print what's in it. False: something doesn't fit.
pub fn check(path: Option<&String>) -> bool {
    let Some(path) = path else { println!("Which file? {} league check ai-league-2026-12-25.json", env!("CARGO_PKG_NAME")); return false };
    // Names in it are someone else's words, and a terminal does what some letters say.
    let plain = |x: &str| league::trim(x, 400);
    let s: Season = match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) { Ok(s) => s, Err(x) => { println!("We can’t read that as a season: {}", plain(&x)); return false } };
    if let Err(x) = league::check(&s) { println!("It doesn’t hold together. {}", plain(&x)); return false }
    println!("It holds together: {}, {} finished.\n", some(s.rounds.len(), "day"), some(s.finished(), "game"));
    // Whoever hands in later gives the day one more code. All of them are here, because any of them may have been posted.
    let sealed = |x: &str| if x.is_empty() { "not sealed".into() } else { code(x) };
    for r in &s.rounds {
        println!("{:<8} {:<20} {}", short_day(&r.card.day), sealed(&r.seal), some(r.card.games.len(), "game"));
        for h in &r.hands { println!("{:<8} {:<20} and {}, {}", "", sealed(&h.seal), s.players.iter().find(|p| p.id == h.answer.player).map_or(String::new(), |p| plain(&p.name)), time::clock(h.answer.at)) }
    }
    println!();
    for (i, r) in s.table().iter().enumerate() { println!("{:>2}. {:<28} {:>11}  {}{}", i + 1, plain(&r.who.name), dollars(r.money()), record(r), if r.who.left.is_some() { "  left" } else { "" }) }
    println!("\nIf a code was posted before the games, compare it with the one here. How games ended isn’t in the code: each one has its market’s name, and Polymarket US says how it ended.");
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use league::{Result_, tests::{joined, season}};
    #[test]
    fn the_headline_says_what_the_table_says() {
        let mut s = season();
        assert_eq!(headline(&s), "The first picks are in");
        // While someone is still thinking, they aren't.
        let later = s.rounds.pop().unwrap();
        let seal = std::mem::take(&mut s.rounds[0].seal);
        assert_eq!(headline(&s), "The first picks are coming in");
        s.rounds[0].seal = seal;
        s.rounds.push(later);
        // The Hornets win at 41¢: the model has them, and the favorite and the home team don't.
        s.rounds[0].results = vec![Result_ { game: 1, pays: 100, at: 7 }];
        s.players.retain(|p| p.kind != Kind::Coin);
        assert_eq!(headline(&s), "Model leads by $244");
        // The Magic win: the house is ahead of the AI. Then both lose.
        s.rounds[0].results = vec![Result_ { game: 1, pays: 0, at: 7 }];
        assert_eq!(headline(&s), "“Always the favorite” and “Always the home team” are tied");
        s.rounds[0].results.push(Result_ { game: 2, pays: 100, at: 8 });
        assert_eq!(headline(&s), "“Always the favorite” is ahead of the AI");
        s.players.retain(|p| p.kind != Kind::Favorite);
        (s.rounds[0].results, s.rounds[1].results) = (vec![Result_ { game: 2, pays: 100, at: 8 }], vec![Result_ { game: 1, pays: 100, at: 8 }]);
        assert_eq!(headline(&s), "Everyone’s losing, and Model the least");
        s.players[1].id = "nobody".into();
        assert_eq!(headline(&s), "Model leads by not betting");
        // Its account was removed under Your agents, and that left one.
        let alone = { let mut s = s.clone(); s.players.truncate(1); s };
        assert_eq!(headline(&alone), "A league needs two players");
        s.rounds.clear();
        assert_eq!(headline(&s), "Today’s sheet is on its way");
    }
    #[test]
    fn the_text_to_post_has_no_words_of_a_model() {
        let mut s = season();
        s.rounds[0].results = vec![Result_ { game: 1, pays: 100, at: 7 }];
        let t = post(&s, "It could all be luck.");
        assert!(t.starts_with("Model leads by") && t.contains("\n1. Model $10,144 (1–0)\n") && t.contains("It could all be luck.") && t.contains(&format!("Dec 25 picks are sealed: {}", code(&s.rounds[1].seal))) && !t.contains("Quoted"), "{t}");
        let c: serde_json::Value = serde_json::from_str(&card(&s, &[])).unwrap();
        assert!(c["rows"][0]["money"] == "$10,144" && c["rows"][0]["up"] == 1 && c["stamp"] == "Could be luck" && c["luck"] == "1 of the 50 finished games it takes before a table says anything." && !c.to_string().contains("Quoted"), "{c}");
        // The house lost the same $100, so it shares a place. The coin fell its own way.
        let places = |s: &Season| { let t = s.table(); t.iter().map(|r| (r.who.id.clone(), place(s, &t, r))).collect::<std::collections::BTreeMap<_, _>>() };
        let p = places(&s);
        assert!(p["m"] == "1" && p["favorite"] == p["home"] && p["favorite"] != "1", "{p:?}");
        // Before a game is over there's no first and no last.
        s.rounds[0].results.clear();
        let (t, c) = (post(&s, "x"), serde_json::from_str::<serde_json::Value>(&card(&s, &[])).unwrap());
        assert!(t.contains("\nModel: 2 picks\n") && !t.contains("1. ") && c["rows"][0]["place"] == "" && c["rows"][0]["record"] == "4 picks" && c["stamp"] == "Sealed" && places(&s).values().all(String::is_empty), "{t}");
    }
    #[test]
    fn whoever_came_later_is_marked_with_the_time() {
        let mut s = joined();
        let page = |s: &Season, now: i64| { let r = &s.rounds[1]; html! { (duel(s, r, &r.card.games[0])) (quiet(s, r, &r.card.games[0])) (roll(s, r, now)) }.into_string() };
        // The sheet had the Magic at 60¢, and it paid 50¢. The house never says a time.
        let t = page(&s, 600);
        assert!(t.contains("In at 7:00 PM, for 50¢.") && t.contains("Claude Code for 50¢") && t.contains(">in at 7:00 PM") && t.matches("7:00 PM").count() == 2 && t.contains("They slept at home."), "{t}");
        s.rounds[1].results = vec![Result_ { game: 1, pays: 0, at: 2_000_000 }];
        // $93.28 for the agent, and $66.66 for each of the two that had the sheet's price.
        let t = page(&s, 2_000_001);
        assert!(t.contains("+$93.28") && t.contains("+$66.66") && t.contains(" each."), "{t}");
        let t = post(&s, "x");
        assert!(t.contains("same games, real prices") && t.contains(&format!("sealed: {}\nPicked later, at the prices of that moment: Claude Code at 7:00 PM.", code(&s.rounds[1].hands[0].seal))), "{t}");
        // The picture says it too, next to its name and nobody else's.
        let marked = |s: &Season| serde_json::from_str::<serde_json::Value>(&card(s, &[])).unwrap()["rows"].as_array().unwrap().iter().filter(|r| r["record"].as_str().unwrap().ends_with(", picked later")).map(|r| r["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(marked(&s), ["Claude Code"]);
        let first = { let mut s = s.clone(); for r in &mut s.rounds { r.results.clear() } card(&s, &[]) };
        assert!(first.contains(", made later\"") && first.matches("later").count() == 1, "{first}");
        // Handed in while the others were still thinking: nobody knew more than anybody.
        let early = { let mut s = joined(); s.rounds[1].hands[0].answer.at = 9; s };
        assert!(after(&early, &early.rounds[1]).is_none() && marked(&early).is_empty() && page(&early, 600).contains("In at 7:00 PM"));
    }
    #[test]
    fn whoever_can_still_hand_in_is_waited_for() {
        let mut s = joined();
        // The day it is at 600 on the clock.
        s.rounds[1].card.day = league::day(time::et(600).n);
        for p in &mut s.players { p.from = s.rounds[1].card.day.clone() }
        assert!(waiting(&s, 600).is_none());
        s.rounds[1].hands.clear();
        let who = |s: &Season, now: i64| waiting(s, now).map(|(l, t)| (unheard(&l), t));
        assert_eq!((who(&s, 600), who(&s, 1_000_000)), (Some(("Claude Code hasn’t handed in yet".into(), 1_000_000)), None));
        let roll = |s: &Season, now: i64| roll(s, &s.rounds[1], now).into_string();
        assert!(roll(&s, 600).contains("Can hand in until 7:16 PM") && roll(&s, 1_000_000).contains("Didn’t hand in") && nudge(&s, 600).into_string().contains(SAY) && nudge(&s, 1_000_000).into_string().is_empty());
        for (i, says) in ["Claude Code and A0 haven’t handed in yet", "3 of your agents haven’t handed in yet"].iter().enumerate() { let p = Player { id: format!("a{i}"), name: format!("A{i}"), ..s.players.last().unwrap().clone() }; s.players.push(p); assert_eq!(who(&s, 600).unwrap().0, *says) }
        s.ended = Some(1);
        assert!(who(&s, 600).is_none());
    }
    #[test]
    fn everyone_has_a_face_of_their_own() {
        let mut s = season();
        s.rounds[0].results = vec![Result_ { game: 1, pays: 100, at: 7 }];
        // Happy when it's ahead, sad when it's behind, and asleep once it's out.
        let of = |s: &Season, id: &str| { let p = s.players.iter().find(|p| p.id == id).unwrap(); face(s, p, feels(&s.row(p))) };
        assert_eq!((of(&s, "m"), of(&s, "favorite")), (faces::agent("m", Mood::Up), faces::finger(Mood::Down)));
        assert_eq!([0, 500, 501, -500, -501].map(mood), [Mood::Calm, Mood::Calm, Mood::Up, Mood::Calm, Mood::Down]);
        let m = s.players.iter().position(|p| p.id == "m").unwrap();
        s.players[m].left = Some("2026-12-26".into());
        assert_eq!(of(&s, "m"), faces::agent("m", Mood::Asleep));
        // Ten AIs, ten colors, and nobody changes when somebody else comes in.
        let one = s.players[m].clone();
        let mut had = vec![];
        for i in 0..9 {
            s.players.push(Player { id: format!("ai-{i}"), left: None, ..one.clone() });
            let now: Vec<String> = s.players.iter().filter(|p| p.kind.ai()).map(|p| face(&s, p, Mood::Calm).shapes[0].0.clone()).collect();
            assert!(now.starts_with(&had), "{now:?}");
            had = now;
        }
        assert_eq!(had.iter().collect::<std::collections::HashSet<_>>().len(), 10, "{had:?}");
        // Past that they repeat, and nothing breaks.
        s.players.push(Player { id: "one-more".into(), ..one });
        assert_eq!(face(&s, s.players.last().unwrap(), Mood::Up), faces::agent("one-more", Mood::Up));
    }
    #[test]
    fn what_a_model_wrote_is_only_text() {
        let mut s = season();
        s.rounds[1].card.answers[3].picks[0].why = "<img src=x onerror=alert(1)></script>".into();
        s.players[3].name = "<b>Model</b>".into();
        let r = &s.rounds[1];
        let t = html! { (duel(&s, r, &r.card.games[0])) (quiet(&s, r, &r.card.games[1])) (roll(&s, r, 0)) }.into_string();
        assert!(t.contains("&lt;img src=x onerror=alert(1)&gt;") && !t.contains("<img") && !t.contains("<b>Model") && !t.contains("<script"));
    }
    #[test]
    fn the_games_they_fight_over_come_first() {
        let s = season();
        let r = &s.rounds[0];
        // One AI can't disagree with itself. The model has the Hornets, and the favorite and the home team have the Magic.
        let h = heat(&s, r, &r.card.games[0]);
        assert!(h.0 == 0 && h.1 && h.2 > 0 && h > heat(&s, r, &r.card.games[1]));
        assert_eq!((hour(720), hour(600), hour(1080), both(&["A", "B", "C"])), ("12:00 PM".into(), "10:00 AM".into(), "6:00 PM".into(), "A, B and C".into()));
    }
}
