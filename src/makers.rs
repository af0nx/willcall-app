//! Makers: whoever decides at which price an order waits. One comes with the app, and anyone can plug in their own: docs/MAKERS.md says how.
//! A maker only ever names a price. The app checks it, never goes over what the customer agreed to, and does the sending.
use crate::{market::{EPS, View}, orders::Order, place};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{sync::LazyLock, time::Duration};

/// Which maker they chose. Empty: the one that comes with the app.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Choice { #[serde(default)] pub url: String }
#[derive(Clone, Debug, PartialEq)]
pub enum Says { /* wait at this price */ At(f64), /* leave it where it is */ Stay, /* take it out of the line */ Leave, /* no answer we can use, and why */ Nothing(String) }

/// What a maker gets to know. Every price is for a share of the side being bought, and none of our own shares are in the line.
/// Nothing here says who the customer is or how much money they have.
pub fn question(o: &Order, v: &View, now: i64) -> Value {
    let (to, side) = (&o.to, |l: &[(f64, f64)]| l.iter().take(20).map(|x| json!([x.0, x.1])).collect::<Vec<_>>());
    json!({
        "v": 1, "now": now,
        "market": { "id": to.slug, "title": to.title, "pick": to.pick, "league": to.league, "start": to.start, "tick": to.tick, "fee": to.rate },
        "book": { "bids": side(&v.buy), "asks": side(&v.sell), "last": v.last, "traded": v.traded, "at": v.at },
        "order": { "id": o.id, "shares": o.shares, "left": o.left(), "max": o.price, "price": o.part.as_ref().map(|p| p.send.price), "since": o.part.as_ref().map(|p| p.at), "ahead": o.ahead, "moves": o.moves, "ends": o.ends },
    })
}
/// A question about a game that doesn't exist, to see if a maker answers. The page shows it too.
pub const EXAMPLE: &str = r#"{
  "v": 1,
  "now": 1798045200000,
  "market": {
    "id": "test", "league": "nba",
    "title": "Hornets at Magic",
    "pick": "Hornets",
    "start": 1798070400000,
    "tick": 0.01, "fee": 0.0695
  },
  "book": {
    "bids": [[0.39, 500], [0.38, 900]],
    "asks": [[0.41, 300], [0.42, 1000]],
    "last": 0.40, "traded": 120000, "at": 1798045184000
  },
  "order": {
    "id": "test", "shares": 50, "left": 50,
    "max": 0.41, "price": null,
    "since": null, "ahead": null,
    "moves": 0, "ends": 1798070400000
  }
}"#;
pub fn example() -> Value { serde_json::from_str(EXAMPLE).expect("ours") }
/// The last minutes before an order's time is up, when the maker that comes with the app goes as high as a line goes. In the lab that saved more than not doing it.
const HURRY: i64 = 10 * 60_000;
/// The maker that comes with the app. It waits where the best buyer waits, goes up when they do, and never comes back down. In the last 10 minutes it waits one step under whoever sells.
fn climb(q: &Value) -> Says {
    let best = q["book"]["bids"][0][0].as_f64();
    let late = q["order"]["ends"].as_i64().zip(q["now"].as_i64()).is_some_and(|(end, now)| end - now < HURRY);
    let under = q["book"]["asks"][0][0].as_f64().zip(q["market"]["tick"].as_f64()).filter(|_| late).map(|(ask, tick)| ask - tick);
    best.into_iter().chain(q["order"]["price"].as_f64()).chain(under).reduce(f64::max).map_or(Says::Nothing("nobody is buying, so there’s no price to go by".into()), Says::At)
}

/// Is it on this computer?
pub fn here(u: &reqwest::Url) -> bool { matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) }
/// An address a maker can have: a program on this computer, or a server over https.
pub fn address(url: &str) -> Result<String, String> {
    let u = reqwest::Url::parse(url.trim()).ok().filter(|u| u.as_str().len() <= 500).ok_or("That isn’t an address. It looks like http://localhost:9000.")?;
    if !u.username().is_empty() || u.password().is_some() { return Err("Leave the name and password out of the address.".into()) }
    let here = here(&u);
    // A rehearsal only ever talks to this computer.
    if here && ["http", "https"].contains(&u.scheme()) || u.scheme() == "https" && !cfg!(feature = "rehearsal") { Ok(u.into()) } else { Err("A maker on another computer needs an address that starts with https.".into()) }
}
// Windows takes 2 seconds to say that nobody is at an address, so we stop knocking after 1 and say so ourselves.
static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| reqwest::Client::builder().timeout(Duration::from_secs(2)).connect_timeout(Duration::from_secs(1)).redirect(reqwest::redirect::Policy::none()).no_proxy().user_agent(place::AGENT).build().expect("could not start"));
/// A maker's answer: {"price": 0.40}, {} to stay, or {"leave": true}.
fn read(b: &[u8]) -> Says {
    let Some(Value::Object(o)) = serde_json::from_slice(b).ok() else { return Says::Nothing("its answer isn’t a JSON object".into()) };
    if o.get("leave") == Some(&Value::Bool(true)) { return Says::Leave }
    match o.get("price") {
        None | Some(Value::Null) => Says::Stay,
        Some(p) => match p.as_f64() { Some(p) if (0.01 - EPS..=0.99 + EPS).contains(&p) => Says::At(p), _ => Says::Nothing("its price isn’t a number from 0.01 to 0.99".into()) },
    }
}
pub async fn ask(c: &Choice, q: &Value) -> Says { if c.url.is_empty() { climb(q) } else { hear(&c.url, q).await.0 } }
/// What the maker at this address says, and its answer word for word.
pub async fn hear(url: &str, q: &Value) -> (Says, String) {
    let mut b = vec![];
    let go = async {
        let mut r = HTTP.post(url).json(q).send().await.map_err(|e| if e.is_timeout() && !e.is_connect() { "it took more than 2 seconds" } else { "nothing answers at its address" }.to_string())?;
        if !r.status().is_success() { return Err(format!("it answered with status {}", r.status().as_u16())) }
        while let Some(x) = r.chunk().await.map_err(|_| "it stopped in the middle of its answer".to_string())? { b.extend_from_slice(&x); if b.len() > 4096 { return Err("its answer is too long".into()) } }
        Ok(read(&b))
    };
    let says = go.await.unwrap_or_else(Says::Nothing);
    (says, String::from_utf8_lossy(&b).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{Clock, How, Target};
    #[test]
    fn what_an_answer_can_be() {
        for (text, says) in [(r#"{"price": 0.4}"#, Says::At(0.4)), ("{}", Says::Stay), (r#"{"price": null}"#, Says::Stay), (r#"{"leave": true, "price": 0.4}"#, Says::Leave), (r#"{"leave": false, "price": 0.4}"#, Says::At(0.4))] { assert_eq!(read(text.as_bytes()), says, "{text}") }
        for text in ["", "0.4", "[]", "null", r#"{"price": "0.4"}"#, r#"{"price": 40}"#, r#"{"price": 0}"#, r#"{"price": -1}"#, r#"{"price": 1e999}"#] { assert!(matches!(read(text.as_bytes()), Says::Nothing(_)), "{text}") }
    }
    #[test]
    fn where_a_maker_can_live() {
        for u in ["http://localhost:9000", " http://127.0.0.1:9000/price?x=1 ", "http://[::1]:9000/"] { assert!(address(u).is_ok(), "{u}") }
        for u in ["", "localhost:9000", "http://example.com/", "http://127.0.0.1.example.com/", "http://10.0.0.1/", "ftp://localhost/", "file:///etc/passwd", "https://me:secret@example.com/"] { assert!(address(u).is_err(), "{u}") }
        assert_eq!(address("https://example.com/maker/abc").is_ok(), cfg!(not(feature = "rehearsal")));
    }
    #[test]
    fn the_climber_goes_up_and_never_down() {
        let q = |best: Value, now: Value| climb(&json!({ "book": { "bids": best }, "order": { "price": now } }));
        assert_eq!((q(json!([[0.39, 5.0]]), Value::Null), q(json!([[0.40, 5.0]]), json!(0.39)), q(json!([[0.37, 5.0]]), json!(0.39))), (Says::At(0.39), Says::At(0.40), Says::At(0.39)));
        assert!(q(json!([]), json!(0.39)) == Says::At(0.39) && matches!(q(json!([]), Value::Null), Says::Nothing(_)));
        assert!(matches!(climb(&example()), Says::At(p) if p == 0.39));
        // In the last 10 minutes, one step under the best seller, and not lower than where it already is.
        let late = |left: i64, ask: Value, price: Value| climb(&json!({ "now": 1_000_000, "market": { "tick": 0.01 }, "book": { "bids": [[0.39, 5.0]], "asks": ask }, "order": { "price": price, "ends": 1_000_000 + left } }));
        assert_eq!((late(HURRY, json!([[0.43, 5.0]]), Value::Null), late(HURRY - 1, json!([[0.43, 5.0]]), Value::Null)), (Says::At(0.39), Says::At(0.43 - 0.01)));
        assert_eq!((late(1, json!([]), json!(0.40)), late(1, json!([[0.38, 5.0]]), json!(0.40))), (Says::At(0.40), Says::At(0.40)));
    }
    /// What we show and test with has the same names as what's really asked.
    #[test]
    fn the_example_is_like_a_real_question() {
        let to = Target { cat: "nba".into(), league: "nba".into(), event: "e".into(), slug: "m".into(), title: "Hornets at Magic".into(), pick: "Hornets".into(), long: true, start: 9_000_000, rate: 0.0695, tick: 0.01, game: true };
        let v = View { buy: vec![(0.39, 500.0)], sell: vec![(0.41, 300.0)], last: Some(0.4), traded: 1.0, open: true, ..View::default() };
        let o = Order::buy("o".into(), to, How::Smart, 20.0, None, 0, &v, Clock { now: 0, pace: 1.0 }).unwrap();
        let (q, e) = (question(&o, &v, 0), example());
        let names = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&q), names(&e));
        for k in ["market", "book", "order"] { assert_eq!(names(&q[k]), names(&e[k]), "{k}") }
        assert_eq!((q["order"]["max"].clone(), q["book"]["bids"][0][0].clone()), (json!(0.41), json!(0.39)));
    }
}
