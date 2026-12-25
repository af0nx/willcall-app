//! Something to show a friend: a picture of the week, or of the agents. This file says what's in it, and `ui/picture.js` draws it on this computer.
//! Every picture says that the money is made up, and calls luck luck. Nobody sees it until the person posts it themselves.
use crate::{faces, market::lock, office::App, orders::{Real, cents, money}, pages::{shell, stranger}, place::NAME, practice::START, results::{ENOUGH, Past}, time, tonight::{idle, portrait}};
use axum::{extract::{Query, State}, http::HeaderMap, response::Response};
use maud::html;
use serde::Deserialize;
use serde_json::{Value, json};

const WEEK: i64 = 7 * 86_400_000;
fn signed(x: f64) -> String { format!("{}{}", if x > 0.004 { "+" } else { "" }, money(x)) }
/// Whole dollars, for the big words.
fn round(x: f64) -> String { if x.abs() < 10.0 { money(x.abs()) } else { money(x.abs().round()) } }
/// The bets that ended this week, oldest first. What they sold themselves counts too.
fn week(a: &Real, now: i64) -> Vec<&Past> { a.history.past.iter().filter(|p| p.end > now - WEEK && p.end <= now).collect() }
/// The sentence people would say out loud. It never says they're good at this.
fn week_line(made: f64, won: usize, n: usize) -> String {
    match (made, won) {
        _ if n >= 4 && won == 0 => format!("0 for {n}. A coin would have done better."),
        (x, _) if x < -0.5 => format!("I’d have lost {} this week. Good thing it’s made-up money.", round(x)),
        (x, _) if x > 0.5 => format!("I’d have made {} this week. My secret is called luck.", round(x)),
        _ => "A whole week of bets, and I’d be right where I started.".into(),
    }
}
/// The same for the agents: who's in front, and by how much. `l`: name, money and finished bets, the richest first, and the person is “You”.
fn crew_line(l: &[(String, f64, usize)]) -> String {
    let (Some(a), Some(you)) = (l.first(), l.iter().find(|x| x.0 == "You")) else { return String::new() };
    let gap = |b: &(String, f64, usize)| round(a.1 - b.1);
    match (a.0 == "You", l.get(1)) { (me, Some(b)) if a.1 - b.1 < 0.5 => if me { format!("{} and I are neck and neck.", b.0) } else if b.0 == "You" { format!("{} and I are neck and neck.", a.0) } else { format!("{} and {} are neck and neck.", a.0, b.0) }, (true, Some(b)) => format!("I’m beating {} by {}. For now.", b.0, gap(b)), (false, _) => format!("{} is beating me by {}.", a.0, gap(you)), _ => String::new() }
}
fn say(p: &Past) -> (&'static str, bool) { match p.paid { None => ("Sold", p.tale.made() >= 0.0), Some(x) if x > 0.995 => ("Won", true), Some(x) if x < 0.005 => ("Lost", false), Some(_) => ("Called off", p.tale.made() >= 0.0) } }
fn one(a: &Real, now: i64) -> Option<Value> {
    let l = week(a, now);
    if l.is_empty() { return None }
    let (made, won, fees) = (l.iter().map(|p| p.tale.made()).sum::<f64>(), l.iter().filter(|p| p.paid.is_some_and(|x| x > 0.995)).count(), l.iter().map(|p| p.tale.fee).sum::<f64>());
    // The ones that decided the week, back in the order they happened.
    let mut top = l.clone();
    top.sort_by(|a, b| b.tale.made().abs().total_cmp(&a.tale.made().abs()));
    top.truncate(5);
    top.sort_by_key(|p| p.end);
    Some(json!({ "app": NAME, "name": "my-week", "head": "My week", "when": format!("{} to {}", time::date(now - WEEK + 86_400_000), time::date(now)), "line": week_line(made, won, l.len()), "big": signed(made), "up": made >= 0.0, "stamp": if made > 0.0 { "Could be luck" } else { "Made-up money" }, "me": portrait("you", a).json(),
        "rows": top.iter().map(|p| { let (word, up) = say(p); json!({ "face": faces::pick(&p.cat, &p.pick).json(), "a": p.pick, "b": format!("{word}, bought at {}", cents((p.tale.spent / p.tale.shares.max(0.01) * 100.0).round() / 100.0)), "c": signed(p.tale.made()), "up": up }) }).collect::<Vec<_>>(),
        "foot": format!("{} bet{}, {won} won. {} in fees.", l.len(), if l.len() == 1 { "" } else { "s" }, money(fees)) }))
}
fn all(a: &Real, others: &[(String, String, Real)]) -> Option<Value> {
    if others.is_empty() || a.history.n + others.iter().map(|x| x.2.history.n).sum::<usize>() == 0 { return None }
    let worth = |x: &Real| x.worth().unwrap_or(START);
    let mut l: Vec<(&str, &str, &Real)> = others.iter().map(|x| (x.0.as_str(), x.1.as_str(), &x.2)).chain([("you", "You", a)]).filter(|x| x.0 == "you" || !idle(x.2)).collect();
    l.sort_by(|x, y| worth(y.2).total_cmp(&worth(x.2)));
    let most = l.iter().map(|x| x.2.history.n).max().unwrap_or(0);
    // Seven fit: the best ones, and always the person.
    let me = l.iter().position(|x| x.0 == "you").unwrap_or(0);
    let line = crew_line(&l.iter().map(|x| (x.1.to_string(), worth(x.2), x.2.history.n)).collect::<Vec<_>>());
    Some(json!({ "app": NAME, "name": "me-and-my-agents", "head": "Me and my agents", "when": "$10,000 each to start", "line": line, "big": "", "up": true, "stamp": if most < ENOUGH { "Could be luck" } else { "Made-up money" }, "me": portrait("you", a).json(),
        "rows": l.iter().enumerate().filter(|x| x.0 == me || x.0 < if me < 7 { 7 } else { 6 }).map(|(i, (id, name, x))| json!({ "face": portrait(id, x).json(), "a": format!("{}. {}", i + 1, if *id == "you" { "Me" } else { name }), "b": format!("{} finished bet{}", x.history.n, if x.history.n == 1 { "" } else { "s" }), "c": money(worth(x)), "up": worth(x) >= START })).collect::<Vec<_>>(),
        "foot": if most < ENOUGH { format!("It takes {ENOUGH} finished games before this says anything.") } else { "The same real prices for everyone.".into() } }))
}

#[derive(Deserialize, Default)]
pub struct Which { #[serde(default)] of: String }
pub async fn page(State(e): State<App>, h: HeaderMap, Query(q): Query<Which>) -> Response {
    if !e.known(&h) { return stranger() }
    let (a, now) = (e.watch(), time::now());
    let others: Vec<(String, String, Real)> = lock(&e.players).seats.iter().map(|(p, x)| (p.id.clone(), p.name.clone(), x.see())).collect();
    let (mine, crew) = (one(&a, now), all(&a, &others));
    let agents = q.of == "agents" || mine.is_none() && crew.is_some() && q.of.is_empty();
    let show = if agents { &crew } else { &mine };
    shell(if agents { "Me and my agents" } else { "My week" }, "scores", 0, html! { div.stack.wide {
        div.till-top { div { h1 { "Something to show" } p { "Drawn on your computer. Nobody sees it until you post it." } }
            div.tabs { a href="/week?of=you" aria-current=[(!agents).then_some("true")] { "Your week" } a href="/week?of=agents" aria-current=[agents.then_some("true")] { "You and your agents" } } }
        @if let Some(p) = show {
            @let text = |k: &str| p[k].as_str().unwrap_or("").to_string();
            div.show { canvas #picture width="1080" height="1350" data-picture=(p) role="img" aria-label=(format!("{} {} {}", text("line"), text("big"), text("foot"))) {}
                div.stack { p.mid { "“" (text("line")) "”" }
                    div.row { button.btn.go type="button" data-picture-save { "Save the picture" } button.btn type="button" data-picture-copy { "Copy it" } button.btn type="button" data-copy=(format!("{} (Practice money at real prices, on {NAME}.)", text("line"))) { "Copy the words" } }
                    p.sm.mut { "It says on it that the money is made up." } } }
        } @else { div.blank.big { p { (if agents { "Here’s where you and your agents go, once one of you has finished a bet." } else { "No bet ended this week, so there’s nothing to show yet." }) } } }
    } })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{orders::Clock, results::{Said, Tale}};
    const NOW: i64 = 1_798_045_200_000;
    fn account(l: &[(i64, Option<f64>, f64, f64)]) -> Real {
        let mut a = Real::practice(START, Clock { now: NOW, pace: 1.0 });
        for (i, (end, paid, spent, back)) in l.iter().enumerate() { a.history.end(Past { cat: "nba".into(), event: format!("g{i}"), slug: format!("s{i}"), title: "Hornets at Magic".into(), pick: format!("Hornets +{i}.5"), at: *end, end: *end, paid: *paid, tale: Tale { shares: 100.0, spent: *spent, back: *back, fee: 1.0, said: vec![Said { by: "Codex".into(), why: "a secret plan".into(), sold: false }], ..Tale::default() } }) }
        a
    }
    #[test]
    fn a_week_is_seven_days_and_says_its_made_up() {
        assert!(one(&account(&[]), NOW).is_none() && one(&account(&[(NOW - WEEK - 1, Some(1.0), 40.0, 100.0)]), NOW).is_none());
        let p = one(&account(&[(NOW - WEEK - 1, Some(1.0), 40.0, 100.0), (NOW - 5, Some(0.0), 40.0, 0.0), (NOW - 4, None, 40.0, 30.0)]), NOW).unwrap();
        assert_eq!((p["big"].as_str(), p["up"].as_bool(), p["stamp"].as_str(), p["foot"].as_str()), (Some("−$50"), Some(false), Some("Made-up money"), Some("2 bets, 0 won. $2 in fees.")));
        assert_eq!(p["line"], "I’d have lost $50 this week. Good thing it’s made-up money.");
        assert_eq!(p["rows"].as_array().unwrap().iter().map(|r| r["b"].as_str().unwrap()).collect::<Vec<_>>(), ["Lost, bought at 40¢", "Sold, bought at 40¢"]);
        // What an agent wrote is between it and them.
        assert!(!p.to_string().contains("secret plan"));
        let p = one(&account(&[(NOW - 5, Some(1.0), 40.0, 100.0)]), NOW).unwrap();
        assert_eq!((p["line"].as_str(), p["stamp"].as_str()), (Some("I’d have made $60 this week. My secret is called luck."), Some("Could be luck")));
        // The five that mattered most, in the order they happened.
        let l: Vec<_> = (0..8).map(|i| (NOW - 100 + i, Some(1.0), 40.0, 41.0 + i as f64)).collect();
        assert_eq!(one(&account(&l), NOW).unwrap()["rows"].as_array().unwrap().iter().map(|r| r["c"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["+$4", "+$5", "+$6", "+$7", "+$8"]);
    }
    #[test]
    fn words_people_would_say() {
        assert_eq!([week_line(-115.2, 1, 4), week_line(62.4, 3, 4), week_line(0.1, 1, 2), week_line(-80.0, 0, 5), week_line(-4.5, 1, 2)], ["I’d have lost $115 this week. Good thing it’s made-up money.", "I’d have made $62 this week. My secret is called luck.", "A whole week of bets, and I’d be right where I started.", "0 for 5. A coin would have done better.", "I’d have lost $4.50 this week. Good thing it’s made-up money."].map(String::from));
        let l = |a: (&str, f64), b: (&str, f64)| crew_line(&[(a.0.into(), a.1, 1), (b.0.into(), b.1, 1)]);
        assert_eq!([l(("Codex", 10_042.0), ("You", 10_000.0)), l(("You", 10_042.0), ("Codex", 10_000.0))], ["Codex is beating me by $42.", "I’m beating Codex by $42. For now."].map(String::from));
        assert!(l(("Codex", 10_000.2), ("You", 10_000.0)).contains("neck and neck"));
        assert!(all(&account(&[]), &[("codex".into(), "Codex".into(), account(&[]))]).is_none());
        let p = all(&account(&[]), &[("codex".into(), "<b>Codex</b>".into(), account(&[(NOW - 5, Some(1.0), 40.0, 100.0)]))]).unwrap();
        assert!(p["foot"].as_str().unwrap().contains("50 finished games") && p["rows"][0]["a"].as_str().unwrap().starts_with("1. "));
        let ten: Vec<_> = (0..9).map(|i| { let mut a = account(&[(NOW - 5, Some(1.0), 40.0, 100.0)]); a.seen = Some(crate::exchange::Whole { cash: START + 1.0 + i as f64, tied: 0.0, held: vec![] }); (format!("a{i}"), format!("Agent {i}"), a) }).collect();
        assert_eq!(all(&account(&[]), &ten).unwrap()["rows"].as_array().unwrap().iter().map(|r| r["a"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["1. Agent 8", "2. Agent 7", "3. Agent 6", "4. Agent 5", "5. Agent 4", "6. Agent 3", "10. Me"]);
        // Whoever reads it would think “You” is them.
        assert!(p.to_string().contains(". Me\"") && !p.to_string().contains("You"));
    }
}
