//! Coming back: what happened while they were away, told like a friend would, in three lines at most, with one thing worth knowing about how they bet.
//! Luck is called luck when they win too, and nothing here says or hints that they should bet more.
use crate::{faces, market::EPS, office::{App, Out, Press, read, write}, orders::{Order, Real, count, money}, pages::gain, results::{ENOUGH, Past}, time, tonight::portrait};
use axum::{Json, extract::State, response::IntoResponse};
use maud::{Html, html};
use serde::{Deserialize, Serialize};
use serde_json::json;

const FILE: &str = "seen.json";
const DAY: i64 = 86_400_000;
/// An open page looks every few seconds, so a quarter of an hour without it means that nobody was here.
const GAP: i64 = 900_000;
/// Until when they said they've seen everything. The rest came later, and older files don't have it.
#[derive(Serialize, Deserialize, Default, Clone)]
struct Seen { at: i64, /* when the first page was last open */ #[serde(default)] here: i64, /* how long nobody had opened it */ #[serde(default)] gone: i64, /* when this visit began, and when the one before it ended */ #[serde(default)] came: i64, #[serde(default)] left: i64, /* agents that had more money than they did */ #[serde(default)] front: Vec<String> }
impl Seen {
    /// Did they have the page open when it happened? What ended while the program was closed is only found out a moment after it opens.
    fn live(&self, from: i64, end: i64) -> bool { from > self.came - GAP || end > self.came + 180_000 }
}
fn seen() -> Seen { read(FILE).ok().flatten().unwrap_or_default() }
fn keep(s: &Seen) -> std::io::Result<()> { write(FILE, &serde_json::to_vec(s).unwrap_or_default()) }
pub async fn got_it(State(e): State<App>, _: Press) -> Out {
    let (a, now) = (e.see(), time::now());
    let front = crate::market::lock(&e.players).seats.iter().filter(|(_, x)| passed(&a, &x.see())).map(|(p, _)| p.id.clone()).collect();
    keep(&Seen { at: now, here: now, gone: 0, front, ..seen() }).map_err(|_| crate::office::no("We couldn’t write that to disk, so nothing changed."))?;
    Ok(Json(json!({})).into_response())
}

/* ---------- in words ---------- */
/// How one bet ended, in a word.
fn how(paid: f64) -> &'static str { if paid > 0.995 { "won" } else if paid < 0.005 { "lost" } else { "ended" } }
fn signed(x: f64) -> String { format!("{}{}", if x > 0.004 { "+" } else { "" }, money(x)) }
/// What a share cost, fee included. That's the chance it needs to break even.
fn each(p: &Past) -> f64 { (p.tale.spent / p.tale.shares.max(EPS)).clamp(0.01, 0.99) }
/// 3 times in 10, or 1 time in 9 when it's rarer than that. Nothing is 10 times in 10.
pub fn times(p: f64) -> String { let n = (p * 10.0).round(); if n > 9.0 { format!("{} times in 100", (p * 100.0).round().min(99.0)) } else if p >= 0.15 { format!("{n} times in 10") } else { format!("1 time in {}", (1.0 / p.max(0.001)).round()) } }
/// An agent that finished a bet and has more money, by more than small change.
fn passed(a: &Real, x: &Real) -> bool { x.history.n > 0 && x.worth().zip(a.worth()).is_some_and(|(x, a)| x > a + 1.0) }
/// Their own bets that ended, newest first, as one line.
pub fn bets(l: &[&Past]) -> Option<String> {
    let won = l.iter().filter(|p| p.paid.is_some_and(|x| x > 0.995)).count();
    let lost = l.iter().filter(|p| p.paid.is_some_and(|x| x < 0.005)).count();
    // Every price taken as the true chance, one game after the other.
    let all = |good: bool| l.iter().map(|p| if good { each(p) } else { 1.0 - each(p) }).product::<f64>();
    match l {
        [] => None,
        [p] => Some(match p.paid {
            Some(x) if x > 0.995 => format!("{} on {} came back as {}. At that price they win about {}, so some of it is luck.", money(p.tale.spent), p.pick, money(p.tale.back), times(each(p))),
            Some(x) if x < 0.005 => format!("{} on {} didn’t come back. At that price they lose about {}, so one loss doesn’t make it a bad pick.", money(p.tale.spent), p.pick, times(1.0 - each(p))),
            _ => format!("{} didn’t get a winner, and {} of your {} came back.", p.title, money(p.tale.back), money(p.tale.spent)),
        }),
        l if won == l.len() => Some(format!("All {won} won. At those prices that happens about {}, so enjoy it and don’t count on it.", times(all(true)))),
        l if lost == l.len() => Some(format!("None of the {lost} won. At those prices that happens about {}. It’s a bad night, not a verdict.", times(all(false)))),
        l => { let by = |a: &&&Past, b: &&&Past| a.tale.made().total_cmp(&b.tale.made()); let (top, low) = (l.iter().max_by(by)?, l.iter().min_by(by)?); Some(format!("You won {won} of {}. {} did best, {}, and {} worst, {}.", l.len(), top.pick, signed(top.tale.made()), low.pick, signed(low.tale.made()))) }
    }
}
/// Orders that left the line. One that never filled cost nothing, and that's worth saying.
fn line(l: &[&Order]) -> Option<String> {
    let none: Vec<_> = l.iter().filter(|o| o.got.shares <= 0.005).collect();
    match (none.as_slice(), l) { ([], []) => None, ([], [o, ..]) => Some(format!("Your turn came for {}: {} shares, with no fee.", o.to.pick, count(o.got.shares))), ([o], _) => Some(format!("Nobody sold you {} at your price, so that one cost nothing.", o.to.pick)), (n, _) => Some(format!("{} orders never got their turn, so they cost nothing.", n.len())) }
}
/// Who did what, or who's in front now. `front`: who already was.
fn agents(a: &Real, others: &[(String, String, Real)], since: i64, front: &[String]) -> Option<String> {
    let games = a.history.n.max(others.iter().map(|x| x.2.history.n).max().unwrap_or(0));
    if let Some((_, name, x)) = others.iter().filter(|(id, _, x)| passed(a, x) && !front.contains(id)).max_by(|a, b| a.2.worth().unwrap_or(0.0).total_cmp(&b.2.worth().unwrap_or(0.0))) { return Some(format!("{name} passed you: {} to your {}.{}", money(x.worth()?), money(a.worth()?), if games < ENOUGH { " So early, that’s mostly luck." } else { "" })) }
    let mut l: Vec<(&str, f64)> = others.iter().filter_map(|(_, name, x)| { let l: Vec<f64> = x.history.past.iter().filter(|p| p.end > since && p.paid.is_some()).map(|p| p.tale.made()).collect(); (!l.is_empty()).then(|| (name.as_str(), l.iter().sum())) }).collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    let say = |(name, made): &(&str, f64)| if made.abs() < 0.005 { format!("{name} came out even") } else { format!("{name} {} {}", if *made > 0.0 { "made" } else { "lost" }, money(made.abs())) };
    match l.as_slice() { [] => None, [x] => Some(format!("Meanwhile, {}.", say(x))), [all @ .., z] if all.len() < 3 => Some(format!("Meanwhile, {} and {}.", all.iter().map(say).collect::<Vec<_>>().join(", "), say(z))), [a, b, rest @ ..] => Some(format!("Meanwhile, {}, {} and {} more finished bets.", say(a), say(b), rest.len())) }
}
/// Things worth knowing about how someone bets, from what they did and never from what they should do next. `l`: finished bets, oldest first.
fn facts(l: &[Past], fees: f64, passed: usize) -> Vec<String> {
    let (mut o, n) = (vec![], l.len());
    let cents = |x: f64| format!("{}¢", (x * 100.0).round());
    if n == 0 { return o }
    if n < 3 { return vec![format!("{} says nothing yet about how good you are. It takes about {ENOUGH} games before skill and luck look different.", if n == 1 { "One finished bet" } else { "Two finished bets" })] }
    let (shares, spent) = l.iter().fold((0.0, 0.0), |m, p| (m.0 + p.tale.shares, m.1 + p.tale.spent));
    let (won, p) = (l.iter().filter(|p| p.paid.is_some_and(|x| x > 0.995)).count(), spent / f64::max(shares, EPS));
    o.push(format!("You pay {} a share on average, so you need to win about {} of 100 just to break even. So far it’s {won} of {n}.", cents(p), (p * 100.0).round()));
    if fees > spent * 0.01 { o.push(format!("Fees took {} so far. Waiting in line has none, but your turn may not come.", money(fees))) }
    let dogs = l.iter().filter(|p| each(p) < 0.5).count();
    if dogs * 3 >= n * 2 { o.push(format!("{dogs} of your {n} picks were underdogs. They lose more often and pay more, so long dry spells are normal.")) } else if dogs * 3 <= n { o.push(format!("{} of your {n} picks were favorites. They win more often and pay less, so one loss can eat a few wins.", n - dogs)) }
    let kick: Vec<bool> = l.iter().filter_map(|p| Some(p.tale.kick.price()? > each(p) + EPS)).collect();
    if kick.len() >= 3 { o.push(format!("In {} of {} games you paid less than the price at the start. That says more about your picks than winning does.", kick.iter().filter(|x| **x).count(), kick.len())) }
    let mut size: Vec<f64> = l.iter().map(|p| p.tale.spent).collect();
    size.sort_by(f64::total_cmp);
    let (mid, top) = (size[n / 2], size[n - 1]);
    if n >= 4 && top >= mid * 3.0 { o.push(format!("Your biggest bet was {}, and most are around {}. One like that decides the whole week.", money(top), money(mid))) }
    if n >= 4 && top <= mid * 1.5 { o.push(format!("You bet about the same every time, {} or so. That’s how one bad night stays one bad night.", money(mid.round()))) }
    // The bet that came after each loss.
    let next: Vec<(f64, f64)> = l.iter().filter(|p| p.paid.is_some_and(|x| x < 0.005)).filter_map(|p| Some((p.tale.spent, l.iter().filter(|x| x.at > p.end).min_by_key(|x| x.at)?.tale.spent))).collect();
    if next.len() >= 2 { let more = next.iter().filter(|x| x.1 > x.0 * 1.25).count(); o.push(if more == 0 { "After a loss you never bet bigger. That’s one of the hardest habits there is.".into() } else { format!("After {more} of your {} losses the next bet was bigger. Good to know, because that’s how losses grow.", next.len()) }) }
    if passed > 0 { o.push(format!("{} you waited for your price and didn’t chase it. Passing on a bad price is a good habit.", if passed == 1 { "Once".into() } else { format!("{passed} times") })) }
    o
}

/* ---------- the page ---------- */
/// Everything that ended since, and the title of the page. None: nothing did.
pub struct News { pub title: String, lines: Vec<String>, pub body: Html }
/// A finished bet as what's left of its ticket, with a rubber stamp.
fn torn(p: &Past, real: bool) -> Html {
    let (word, t) = (how(p.paid.unwrap_or(0.0)), &p.tale);
    html! { li.torn.won[word == "won"].lost[word == "lost"] { (faces::pick(&p.cat, &p.pick).svg(""))
        div { p { b { (p.pick) " " (word) } } p.sm.mut { (p.title) @if real { ", real money from " a href="/notebook" { "your notebook" } } } p.sm { "Cost " (money(t.spent)) ", paid " (money(t.back)) "." } }
        div.res { b.big { (gain(t.made())) } span.stamp data-once={ "end " (p.slug) (p.end) } aria-hidden="true" { (match word { "won" => "Won", "lost" => "Lost", _ => "Called off" }) } } } }
}
fn news(a: &Real, notes: &[Past], others: &[(String, String, Real)], s: &Seen, now: i64) -> Option<News> {
    // What they sold themselves is no news. Neither is an order they took out.
    let l: Vec<&Past> = a.history.past.iter().rev().filter(|p| p.end > s.at && p.paid.is_some()).collect();
    // A turn that came while they were looking is on its ticket already.
    let left: Vec<&Order> = a.orders.iter().filter(|o| o.waits() && o.end.is_some_and(|t| t > s.at && if o.got.shares > 0.005 { t > s.left && !s.live(o.at, t) } else { !o.quit.as_deref().is_some_and(|q| q.starts_with("You ")) })).collect();
    let rest: Vec<_> = others.iter().filter(|x| x.2.history.past.iter().any(|p| p.end > s.at && p.paid.is_some())).collect();
    if l.is_empty() && left.is_empty() && rest.is_empty() && notes.is_empty() { return None }
    let made: f64 = l.iter().map(|p| p.tale.made()).sum();
    let title = match l.as_slice() { [] => "Since you last looked".into(), [p] => format!("{} {}: {}", p.pick, how(p.paid.unwrap_or(0.0)), signed(made)), _ => format!("{} bets ended: {}", l.len(), signed(made)) };
    let real = match notes { [] => None, [p] => Some(format!("Your real bet on {} {} too: {}.", p.pick, how(p.paid.unwrap_or(0.0)), signed(p.tale.made()))), l => Some(format!("{} of your real bets ended: {}.", l.len(), signed(l.iter().map(|p| p.tale.made()).sum()))) }.map(|x| if l.is_empty() { x.replace(" too:", ":") } else { x });
    let lines: Vec<String> = [bets(&l), real.or_else(|| line(&left)), agents(a, others, s.at, &s.front)].into_iter().flatten().collect();
    let waited = a.orders.iter().filter(|o| o.waits() && o.end.is_some_and(|t| now - t < 7 * DAY) && o.got.shares <= 0.005 && o.quit.is_none()).count();
    let recent = &a.history.past[a.history.past.len().saturating_sub(40)..];
    let known = facts(recent, a.history.fees, waited);
    let fact = known.get(time::et(now).n.unsigned_abs() as usize % known.len().max(1)).cloned();
    let live = l.iter().map(|p| (p.at, p.end)).chain(left.iter().map(|o| (o.at, o.end.unwrap_or(0)))).chain(rest.iter().flat_map(|x| x.2.history.past.iter().filter(|p| p.end > s.at).map(|p| (p.at, p.end)))).chain(notes.iter().map(|p| (p.at, p.end))).all(|(from, end)| s.live(from, end));
    let body = html! { section.dawn aria-label="Since you last looked" { div.stack {
        div.tale { p.lead { (if live { "Just now".into() } else if s.gone > 36 * 3_600_000 { format!("It’s been {}. Here’s what you missed.", days(s.gone)) } else { "While you were away".into() }) } @for x in &lines { p { (x) } } @if let Some(x) = &fact { p.fact { b { "Worth knowing" } " " (x) } } }
        div.row { button.btn.go type="button" data-do="/api/seen" { "Got it" } @if !l.is_empty() { a.btn href="/week" { "Show someone" } } } }
        div.stack { ul.torns { @for p in l.iter().take(6) { (torn(p, false)) } @for p in notes.iter().rev().take(6) { (torn(p, true)) }
            @for o in left.iter().take(6) { li.torn { (faces::pick(&o.to.cat, &o.to.pick).svg("")) div { p { b { (o.to.pick) } " " span.mut.sm { (o.to.title) ", in line" } } p.sm { (o.note) } } } }
            @for (id, name, x) in &rest { @let l: Vec<f64> = x.history.past.iter().filter(|p| p.end > s.at && p.paid.is_some()).map(|p| p.tale.made()).collect(); li.torn { (portrait(id, x).svg("")) div { p { b { (name) } } p.sm.mut { (l.len()) (if l.len() == 1 { " bet" } else { " bets" }) " ended. " a href={ "/results/" (id) } { (if l.len() == 1 { "See it" } else { "See them" }) } } } div.res { b.big { (gain(l.iter().sum())) } } } } }
            @if l.len() > 6 || left.len() > 6 { p.sm { "The rest are in " a href="/results" { "your results" } "." } } }
    } };
    Some(News { title, lines, body })
}
fn days(ms: i64) -> String { let n = (ms as f64 / DAY as f64).round() as i64; if n < 2 { "a day and a half".into() } else { format!("{n} days") } }
/// What happened since they last pressed “Got it”. It also remembers that they were here.
pub fn since(e: &App, a: &Real, others: &[(String, String, Real)], now: i64) -> Option<News> {
    let mut s = seen();
    if now < s.here || now - s.here > 60_000 {
        if now < s.here || now - s.here > GAP { if s.here > 0 && now - s.here > DAY / 2 { s.gone = now - s.here } (s.left, s.came) = (s.here.min(now), now) }
        s.here = now;
        let _ = keep(&s);
    }
    let r = news(a, &e.notes.ended(s.at), others, &s, now);
    // The three lines are the story, and a page with more of them would be a report again.
    debug_assert!(r.as_ref().is_none_or(|n| n.lines.len() <= 3));
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{orders::Clock, results::Tale};
    const NOW: i64 = 1_798_045_200_000;
    fn past(i: usize, end: i64, paid: Option<f64>, spent: f64, back: f64) -> Past { Past { cat: "nba".into(), event: format!("g{i}"), slug: format!("s{i}"), title: "Hornets at Magic".into(), pick: "Hornets".into(), at: end - 1000, end, paid, tale: Tale { shares: 100.0, spent, back, ..Tale::default() } } }
    fn account(ends: &[(i64, Option<f64>, f64)]) -> Real {
        let mut a = Real::practice(10_000.0, Clock { now: NOW, pace: 1.0 });
        for (i, (end, paid, back)) in ends.iter().enumerate() { a.history.end(past(i, *end, *paid, 40.0, *back)) }
        a
    }
    fn at(t: i64) -> Seen { Seen { at: t, ..Seen::default() } }
    #[test]
    fn last_night_comes_first() {
        let title = |a: &Real, since| news(a, &[], &[], &at(since), NOW).map(|n| n.title);
        assert_eq!(title(&account(&[(NOW + 5, Some(1.0), 100.0)]), NOW).as_deref(), Some("Hornets won: +$60"));
        assert_eq!(title(&account(&[(NOW + 5, Some(0.0), 0.0)]), NOW).as_deref(), Some("Hornets lost: −$40"));
        assert_eq!(title(&account(&[(NOW + 5, Some(0.0), 0.0), (NOW + 6, Some(1.0), 100.0)]), NOW).as_deref(), Some("2 bets ended: +$20"));
        // Seen already, and what they cashed out themselves.
        assert_eq!((title(&account(&[(NOW - 5, Some(1.0), 100.0)]), NOW), title(&account(&[(NOW + 5, None, 60.0)]), NOW)), (None, None));
        // An agent's bets don't count as theirs.
        let n = news(&account(&[]), &[], &[("scout".into(), "Scout".into(), account(&[(NOW + 5, Some(1.0), 100.0)]))], &at(NOW), NOW).unwrap();
        assert!(n.title == "Since you last looked" && n.body.into_string().contains("/results/scout"));
    }
    #[test]
    fn what_they_saw_happen_isnt_told_as_missed() {
        let lead = |bought: i64, came: i64, gone: i64| { let mut a = account(&[(NOW, Some(1.0), 100.0)]); a.history.past[0].at = NOW - bought; news(&a, &[], &[], &Seen { came: NOW - came, gone, ..Seen::default() }, NOW).unwrap().body.into_string() };
        // Bought during this visit, or over after they'd been here for a while.
        assert!(lead(60_000, 90_000, 0).contains("Just now") && lead(DAY, 600_000, 0).contains("Just now"));
        // Found out right after opening, so it ended while they were gone.
        assert!(lead(DAY, 5000, 0).contains("While you were away") && lead(6 * DAY, 5000, 5 * DAY).contains("It’s been 5 days."));
    }
    #[test]
    fn it_tells_the_night_like_a_friend() {
        let one = |paid: f64| { let p = past(0, NOW, Some(paid), 40.0, paid * 100.0); bets(&[&p]).unwrap() };
        assert_eq!(one(1.0), "$40 on Hornets came back as $100. At that price they win about 4 times in 10, so some of it is luck.");
        assert_eq!(one(0.0), "$40 on Hornets didn’t come back. At that price they lose about 6 times in 10, so one loss doesn’t make it a bad pick.");
        assert_eq!(one(0.5), "Hornets at Magic didn’t get a winner, and $50 of your $40 came back.");
        let l = [past(0, NOW, Some(1.0), 40.0, 100.0), past(1, NOW, Some(1.0), 40.0, 100.0), past(2, NOW, Some(1.0), 40.0, 100.0)];
        assert_eq!(bets(&l.iter().collect::<Vec<_>>()).unwrap(), "All 3 won. At those prices that happens about 1 time in 16, so enjoy it and don’t count on it.");
        let l = [past(0, NOW, Some(0.0), 40.0, 0.0), past(1, NOW, Some(0.0), 40.0, 0.0)];
        assert_eq!(bets(&l.iter().collect::<Vec<_>>()).unwrap(), "None of the 2 won. At those prices that happens about 4 times in 10. It’s a bad night, not a verdict.");
        let l = [past(0, NOW, Some(0.0), 30.0, 0.0), past(1, NOW, Some(1.0), 40.0, 100.0)];
        assert_eq!(bets(&l.iter().collect::<Vec<_>>()).unwrap(), "You won 1 of 2. Hornets did best, +$60, and Hornets worst, −$30.");
    }
    #[test]
    fn nothing_is_a_sure_thing() {
        assert_eq!([0.02, 0.11, 0.15, 0.42, 0.94, 0.95, 0.97, 1.0].map(times), ["1 time in 50", "1 time in 9", "2 times in 10", "4 times in 10", "9 times in 10", "95 times in 100", "97 times in 100", "99 times in 100"]);
    }
    #[test]
    fn an_agent_that_passes_you_is_told_once() {
        let mut x = account(&[(NOW + 5, Some(1.0), 100.0)]);
        x.seen.as_mut().unwrap().cash = 10_060.0;
        let (a, l) = (account(&[]), [("codex".to_string(), "Codex".to_string(), x)]);
        assert_eq!(agents(&a, &l, NOW, &[]).unwrap(), "Codex passed you: $10,060 to your $10,000. So early, that’s mostly luck.");
        assert_eq!(agents(&a, &l, NOW, &["codex".into()]).unwrap(), "Meanwhile, Codex made $60.");
        let (known, some) = (["codex".to_string()], |n: usize| (0..n).map(|i| (format!("a{i}"), format!("A{i}"), account(&[(NOW + 5, Some(0.0), 0.0)]))).chain(l.iter().cloned()).collect::<Vec<_>>());
        assert_eq!(agents(&a, &some(1), NOW, &known).unwrap(), "Meanwhile, Codex made $60 and A0 lost $40.");
        assert_eq!(agents(&a, &some(2), NOW, &known).unwrap(), "Meanwhile, Codex made $60, A0 lost $40 and A1 lost $40.");
        assert_eq!(agents(&a, &some(5), NOW, &known).unwrap(), "Meanwhile, Codex made $60, A0 lost $40 and 4 more finished bets.");
        assert_eq!(agents(&a, &l, NOW + 5, &["codex".into()]), None);
        // Money that only moved, without a finished bet, passes nobody.
        let mut y = account(&[]);
        y.seen.as_mut().unwrap().cash = 10_060.0;
        assert_eq!(agents(&a, &[("codex".into(), "Codex".into(), y)], NOW, &[]), None);
    }
    #[test]
    fn what_is_worth_knowing_comes_from_what_they_did() {
        let day = |i: i64| NOW + i * DAY;
        assert!(facts(&[], 0.0, 0).is_empty() && facts(&[past(0, NOW, Some(1.0), 40.0, 100.0)], 0.0, 0)[0].starts_with("One finished bet says nothing yet"));
        let same: Vec<Past> = (0..6).map(|i| past(i as usize, day(i), Some(if i % 3 == 0 { 1.0 } else { 0.0 }), 40.0, 0.0)).collect();
        let f = facts(&same, 5.0, 1).join("\n");
        for x in ["You pay 40¢ a share on average, so you need to win about 40 of 100 just to break even. So far it’s 2 of 6.", "Fees took $5 so far.", "6 of your 6 picks were underdogs.", "You bet about the same every time, $40 or so.", "After a loss you never bet bigger.", "Once you waited for your price"] { assert!(f.contains(x), "{x} not in {f}") }
        // The one who chases losses hears it, without being told off.
        let mut wild = same.clone();
        for (i, x) in [40.0, 20.0, 60.0, 180.0, 20.0, 20.0].into_iter().enumerate() { wild[i].tale.spent = x; wild[i].tale.shares = x * 1.6 }
        let f = facts(&wild, 0.0, 0).join("\n");
        for x in ["After 2 of your 3 losses the next bet was bigger.", "Your biggest bet was $180, and most are around $40.", "6 of your 6 picks were favorites."] { assert!(f.contains(x), "{x} not in {f}") }
    }
    #[test]
    fn nothing_here_asks_anyone_to_bet_more() {
        let code = include_str!("morning.rs").split("#[cfg(test)]").next().unwrap().to_lowercase() + &include_str!("tonight.rs").split("#[cfg(test)]").next().unwrap().to_lowercase();
        for x in ["on fire", "streak", "bet again", "don’t miss", "hurry", "last chance", "win back", "your next bet", "hot hand", "level up", "in a row!"] { assert!(!code.contains(x), "{x}") }
    }
}
