//! Polymarket US, with the key the customer made for themselves.
//! Every signed request leaves through one door, because the exchange counts them by this computer's address.
use crate::{exchange::*, market::{lock, num}, place, time as tempo, vault::Secret};
use aws_lc_rs::signature::Ed25519KeyPair;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::{LazyLock, Mutex, atomic::{AtomicUsize, Ordering::SeqCst}}, time::Duration};
use tokio::time::Instant;
use zeroize::Zeroizing;

/* ---------- one door for everyone ---------- */
/// Cancels go first, then orders, then questions.
#[derive(Clone, Copy)]
enum Rank { Cancel, Order, Read }
/// The exchange takes 25 requests a second from one address, and live prices use up to 14 of them. Nine are for customers, which leaves some room.
const GAP: f64 = 0.111;
struct Gate { gap: f64, /* when the next one may go, and how many times in a row we were told to slow down */ next: Mutex<(Instant, u32)>, line: [AtomicUsize; 3], turn: [tokio::sync::Mutex<()>; 3] }
struct Spot<'a>(&'a AtomicUsize);
impl Drop for Spot<'_> { fn drop(&mut self) { self.0.fetch_sub(1, SeqCst); } }
impl Gate {
    fn new(pace: f64) -> Self { Gate { gap: GAP * pace, next: Mutex::new((Instant::now(), 0)), line: Default::default(), turn: Default::default() } }
    async fn pass(&self, r: Rank) {
        let r = r as usize;
        self.line[r].fetch_add(1, SeqCst);
        // Also when whoever is waiting here gives up.
        let _spot = Spot(&self.line[r]);
        let _turn = self.turn[r].lock().await;
        loop {
            let at = {
                let (mut n, now) = (lock(&self.next), Instant::now());
                if n.0 <= now && self.line[..r].iter().all(|l| l.load(SeqCst) == 0) { n.0 = now + Duration::from_secs_f64(self.gap); return }
                n.0.max(now + Duration::from_millis(3))
            };
            tokio::time::sleep_until(at).await;
        }
    }
    /// Too many requests: everybody stops for a second, then two, then four.
    fn slow(&self) { let mut n = lock(&self.next); n.1 = (n.1 + 1).min(5); n.0 = n.0.max(Instant::now() + Duration::from_secs_f64(self.gap / GAP * f64::from(1 << (n.1 - 1)))) }
    fn fine(&self) { lock(&self.next).1 = 0 }
}
struct Door { http: reqwest::Client, trade: String, public: String, gate: Gate, /* price step and smallest amount of each market */ steps: Mutex<HashMap<String, (Instant, f64, f64)>> }
static DOOR: LazyLock<Door> = LazyLock::new(|| {
    let pace = place::pace();
    // Never follow an address that sends a signed request elsewhere, and never let the client send something twice by itself.
    let http = reqwest::Client::builder().timeout(Duration::from_secs_f64(12.0 * pace)).redirect(reqwest::redirect::Policy::none()).retry(reqwest::retry::never()).user_agent(place::AGENT).build().expect("could not start");
    Door { http, trade: place::trade(), public: place::public(), gate: Gate::new(pace), steps: Mutex::default() }
});

/* ---------- money in exact steps ---------- */
/// Prices and shares in whole millionths, so nothing is ever 0.30000000000000004.
const ONE: i64 = 1_000_000;
fn micro(x: f64) -> i64 { (x * ONE as f64).round() as i64 }
fn dec(x: i64) -> String { let s = format!("{}.{:06}", x / ONE, x % ONE); let t = s.trim_end_matches('0'); if t.len() < s.len() - 4 { s[..s.len() - 4].into() } else { t.into() } }
/// The same order on the market's own steps, with the price the exchange wants, which is always the long side's.
/// Rounding never costs the customer anything: not more for a share, not less for it, and never more shares.
pub fn fit(s: &Send, tick: f64, step: f64) -> Option<(Send, i64, i64)> {
    let (t, q, p) = (micro(tick).max(1), micro(step).max(1), micro(s.price));
    // Buying the long side and selling the short one both bid for long shares, so lower is better. The other two offer them, so higher is.
    let want = if s.long { p } else { ONE - p };
    let v = if s.long == s.buy { want.div_euclid(t) * t } else { -(-want).div_euclid(t) * t };
    let n = micro(s.shares).div_euclid(q) * q;
    let price = (if s.long { v } else { ONE - v }) as f64 / ONE as f64;
    ((10_000..=990_000).contains(&v) && n > 0).then(|| (Send { price, shares: n as f64 / ONE as f64, ..s.clone() }, v, n))
}
fn body(s: &Send, price: i64, shares: i64) -> Value {
    let mut b = json!({
        "marketSlug": s.slug, "type": "ORDER_TYPE_LIMIT", "price": { "value": dec(price), "currency": "USD" },
        "quantity": if shares % ONE == 0 { json!(shares / ONE) } else { json!(shares as f64 / ONE as f64) },
        "intent": match (s.buy, s.long) { (true, true) => "ORDER_INTENT_BUY_LONG", (false, true) => "ORDER_INTENT_SELL_LONG", (true, false) => "ORDER_INTENT_BUY_SHORT", (false, false) => "ORDER_INTENT_SELL_SHORT" },
        "manualOrderIndicator": if s.human { "MANUAL_ORDER_INDICATOR_MANUAL" } else { "MANUAL_ORDER_INDICATOR_AUTOMATIC" },
    });
    let more = match s.life {
        Life::Now => json!({ "tif": "TIME_IN_FORCE_IMMEDIATE_OR_CANCEL", "synchronousExecution": true, "maxBlockTime": "5" }),
        Life::Until(t) => json!({ "tif": "TIME_IN_FORCE_GOOD_TILL_DATE", "goodTillTime": utc(t), "participateDontInitiate": true }),
    };
    if let (Value::Object(b), Value::Object(m)) = (&mut b, more) { b.extend(m) }
    b
}
/// 2026-12-24T00:00:00Z
fn utc(ms: i64) -> String {
    let (s, (y, m, d)) = (ms.rem_euclid(86_400_000) / 1000, tempo::civil(ms.div_euclid(86_400_000)));
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/* ---------- what the answers mean ---------- */
/// Their reasons, in our words.
fn words(text: &str) -> String {
    let t = text.to_uppercase();
    let has = |l: &[&str]| l.iter().any(|x| t.contains(x));
    if has(&["INSUFFICIENT"]) { "There isn’t enough money free in your account there." }
    else if has(&["WOULD_CROSS", "POST_ONLY", "POST ONLY", "PARTICIPATE"]) { "Someone already sells at that price, so it would have bought right away instead of waiting." }
    else if has(&["SELF_MATCH", "SELF-MATCH", "SELF MATCH"]) { "You have an order of your own on the other side at that price." }
    else if has(&["CLOSED", "MAINTENANCE"]) { "The market is closed right now." }
    else if has(&["UNKNOWN_MARKET"]) { "They don’t have this market anymore." }
    else if has(&["PRICE_INCREMENT", "OUT_OF_BOUNDS"]) { "They don’t allow that price in this market." }
    else if has(&["QUANTITY"]) { "They don’t allow that number of shares in this market." }
    else if has(&["NO_LIQUIDITY"]) { "Nobody was on the other side." }
    else if late(text) { "They were too slow for a moment, so they dropped it to protect you from an old price." }
    else { "They didn’t say why." }.into()
}
/// Both mean the exchange was slow, and that nothing happened.
fn late(text: &str) -> bool { ["Max Delay Exceeded", "Global Rate Limit"].iter().any(|x| text.contains(x)) }
/// What an answer that isn't a yes means. For something we sent, only what surely did nothing counts as refused.
fn verdict(status: u16, text: &str, sent: bool) -> Oops {
    let unsure = ["ORDER_OUTCOME_UNKNOWN", "ABORTED"].iter().any(|x| text.contains(x));
    match status {
        _ if sent && unsure => Oops::Unknown,
        401 => Oops::Key,
        429 => Oops::Later,
        400 | 404 | 422 if sent && late(text) => Oops::Later,
        403 => Oops::No("They don’t let this account do that right now. Check your account there.".into()),
        400 | 404 | 422 => Oops::No(words(text)),
        _ if sent => Oops::Unknown,
        _ => Oops::Later,
    }
}
/// One order as they show it, in the terms of what we sent. None if it isn't that order.
fn read(o: &Value, s: &Send) -> Option<Seen> {
    if o["marketSlug"] != s.slug.as_str() || o["side"] != if s.long == s.buy { "BID" } else { "ASK" } { return None }
    let filled = num(&o["cumQuantity"]).unwrap_or(0.0);
    // Their average is the long side's. Without one, assume the worst price we agreed to.
    let each = num(&o["avgPx"]).filter(|p| *p > 0.0).map_or(s.price, |p| if s.long { p } else { 1.0 - p });
    let state = match o["state"].as_str()?.trim_start_matches("ORDER_STATE_") {
        "PENDING_NEW" | "PENDING_RISK" => Where::Sending,
        "FILLED" => Where::Filled,
        "CANCELED" | "EXPIRED" | "REPLACED" => Where::Over,
        "REJECTED" => Where::Refused(String::new()),
        // Anything we don't know may still trade.
        _ => Where::Waiting,
    };
    Some(Seen { id: o["id"].as_str()?.into(), state, filled, usd: (filled * each * 1e6).round() / 1e6, fee: num(&o["commissionNotionalTotalCollected"]).unwrap_or(0.0) })
}
/// The reason inside an answer that says the order got there and was then refused.
fn why(v: &Value) -> Option<String> {
    let x = v["executions"].as_array()?.iter().find(|x| x["type"] == "EXECUTION_TYPE_REJECTED")?;
    Some(words(&format!("{} {}", x["orderRejectReason"].as_str().unwrap_or(""), x["text"].as_str().unwrap_or(""))))
}
fn plain(s: &str) -> bool { !s.is_empty() && s.len() <= 200 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) }
fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/* ---------- what anyone can ask, without a key ---------- */
/// The price step and the smallest amount of a market. They hardly ever change.
async fn steps(slug: &str) -> Said<(f64, f64)> {
    if !plain(slug) { return Err(Oops::No("They don’t have this market.".into())) }
    let d = &*DOOR;
    if let Some(x) = lock(&d.steps).get(slug).filter(|x| x.0.elapsed() < Duration::from_secs(600)) { return Ok((x.1, x.2)) }
    d.gate.pass(Rank::Order).await;
    let r = d.http.get(format!("{}/v1/market/slug/{slug}", d.public)).send().await.map_err(|_| Oops::Later)?;
    if !r.status().is_success() { return Err(Oops::Later) }
    let v: Value = r.json().await.map_err(|_| Oops::Later)?;
    let m = &v["market"];
    // Whole shares and whole cents fit every market we know.
    let x = (num(&m["orderPriceMinTickSize"]).filter(|t| *t > 0.0 && *t < 0.5).unwrap_or(0.01), num(&m["minimumTradeQty"]).filter(|q| *q > 0.0).unwrap_or(1.0));
    let mut l = lock(&d.steps);
    if l.len() > 2000 { l.clear() }
    l.insert(slug.into(), (Instant::now(), x.0, x.1));
    Ok(x)
}
async fn exact(s: &Send) -> Said<(Send, i64, i64)> { let (t, q) = steps(&s.slug).await?; fit(s, t, q).ok_or(Oops::No("They don’t allow that price or that number of shares in this market.".into())) }
/// The same order on this market's own steps.
pub async fn on_steps(s: &Send) -> Said<Send> { Ok(exact(s).await?.0) }

/* ---------- one customer ---------- */
pub struct Us { id: String, pair: Ed25519KeyPair }
impl Us {
    /// The Key ID and the Secret Key, as Polymarket shows them once. None if they can't be what they should be.
    pub fn with(id: &str, secret: &Secret) -> Option<Us> {
        let raw = Zeroizing::new(B64.decode(secret.show().trim()).ok()?);
        let pair = Ed25519KeyPair::from_seed_unchecked(raw.get(..32)?).ok()?;
        (plain(id) && id.len() >= 8).then(|| Us { id: id.into(), pair })
    }
    fn sign(&self, at: i64, method: &str, path: &str) -> String { B64.encode(self.pair.sign(format!("{at}{method}{path}").as_bytes())) }
    /// One signed request. `send` makes it a POST: our name for the order, if it is one, and the body.
    async fn ask(&self, rank: Rank, path: &str, query: &str, send: Option<(&str, Value)>) -> Said<Value> {
        let (d, sent) = (&*DOOR, send.is_some());
        d.gate.pass(rank).await;
        // Signed only now, because a signature is good for 30 seconds. The query isn't part of it.
        let (at, method) = (tempo::now(), if sent { "POST" } else { "GET" });
        let sig = self.sign(at, method, path);
        let url = format!("{}{path}{}{query}", d.trade, if query.is_empty() { "" } else { "?" });
        let mut r = if sent { d.http.post(url) } else { d.http.get(url) }.header("X-PM-Access-Key", &self.id).header("X-PM-Timestamp", at).header("X-PM-Signature", &sig);
        if let Some((key, b)) = send { r = r.json(&b); if !key.is_empty() { r = r.header("Idempotency-Key", key) } }
        let unsure = if sent { Oops::Unknown } else { Oops::Later };
        let r = match r.send().await {
            Ok(r) => r,
            // Never even connected, so nothing left this computer.
            Err(x) if x.is_connect() => { eprintln!("polymarket us: {method} {path} couldn’t connect"); return Err(Oops::Later) }
            Err(x) => { eprintln!("polymarket us: {method} {path} got no answer: {}", x.without_url()); return Err(unsure) }
        };
        let s = r.status();
        let off = r.headers().get("date").and_then(|d| tempo::rfc(d.to_str().ok()?)).is_some_and(|d| (d - tempo::now()).abs() > 20_000);
        let Ok(b) = r.bytes().await else { return Err(unsure) };
        if s.as_u16() == 429 { d.gate.slow() } else { d.gate.fine() }
        if s.is_success() { return serde_json::from_slice(&b).map_err(|_| unsure) }
        let text = String::from_utf8_lossy(&b).replace(&self.id, "(key)").replace(&sig, "(signature)");
        eprintln!("polymarket us: {method} {path} answered {}: {}", s.as_u16(), text.chars().take(300).collect::<String>());
        // With our own clock wrong every signature is, and that says nothing about the customer's key.
        if s.as_u16() == 401 && off { eprintln!("polymarket us: this computer’s clock is wrong"); return Err(Oops::Later) }
        Err(verdict(s.as_u16(), &text, sent))
    }

    pub async fn place(&self, s: &Send) -> Said<Seen> {
        let (s, price, shares) = exact(s).await?;
        let v = self.ask(Rank::Order, "/v1/orders", "", Some((&s.key, body(&s, price, shares)))).await?;
        let Some(id) = v["id"].as_str().filter(|x| plain(x)) else { return Err(Oops::Unknown) };
        // It got there. What came of it is read from the order itself, because their answer can come before the end.
        Ok(match self.look(id, &s).await {
            Ok(Seen { state: Where::Refused(_), id, .. }) => Seen { id, state: Where::Refused(why(&v).unwrap_or_else(|| words(""))), filled: 0.0, usd: 0.0, fee: 0.0 },
            Ok(x) => x,
            Err(_) => Seen { id: id.into(), state: why(&v).map_or(Where::Sending, Where::Refused), filled: 0.0, usd: 0.0, fee: 0.0 },
        })
    }
    pub async fn look(&self, id: &str, s: &Send) -> Said<Seen> {
        if !plain(id) { return Err(Oops::No("They don’t know this order.".into())) }
        let v = self.ask(Rank::Read, &format!("/v2/order/{id}"), "", None).await?;
        read(&v["order"], s).ok_or_else(|| { eprintln!("polymarket us: order {id} isn’t the one we sent"); Oops::Later })
    }
    async fn line(&self) -> Said<Vec<Value>> { let v = self.ask(Rank::Read, "/v2/orders/open", "", None).await?; v["orders"].as_array().cloned().ok_or(Oops::Later) }
    pub async fn find(&self, s: &Send, since: i64) -> Said<Option<Seen>> {
        // It was put on the market's steps before it was sent, so it has to be there exactly like this.
        let is = |v: &Value, x: f64| num(v).is_some_and(|v| micro(v) == micro(x));
        Ok(self.line().await?.iter().filter(|o| is(&o["price"], if s.long { s.price } else { 1.0 - s.price }) && is(&o["quantity"], s.shares) && num(&o["create_time_ms"]).is_none_or(|t| t as i64 >= since)).find_map(|o| read(o, s)))
    }
    /// The market is needed too, even though they already know the order.
    pub async fn cancel(&self, id: &str, slug: &str) -> Said<()> { if plain(id) { self.ask(Rank::Cancel, &format!("/v1/order/{id}/cancel"), "", Some(("", json!({ "marketSlug": slug })))).await.map(|_| ()) } else { Err(Oops::No("They don’t know this order.".into())) } }

    pub async fn trades(&self, slug: &str, since: i64) -> Said<Vec<Trade>> {
        let (mut out, mut next) = (vec![], String::new());
        for _ in 0..10 {
            let v = self.ask(Rank::Read, "/v1/portfolio/activities", &format!("limit=100&types=ACTIVITY_TYPE_TRADE&marketSlug={}{next}", enc(slug)), None).await?;
            let l: Vec<Trade> = v["activities"].as_array().ok_or(Oops::Later)?.iter().filter_map(|a| {
                let t = &a["trade"];
                Some(Trade { id: t["id"].as_str()?.into(), slug: t["marketSlug"].as_str()?.into(), price: num(&t["price"])?, shares: num(&t["qtyDecimal"])?.abs(), at: tempo::iso(t["createTime"].as_str()?)?, taker: t["isAggressor"] == true, void: ["TRADE_STATE_BUSTED", "TRADE_STATE_REJECTED"].iter().any(|s| t["state"] == *s) })
            }).collect();
            // Newest first, so an old one means there's nothing else to see.
            let more = v["nextCursor"].as_str().filter(|c| !c.is_empty() && v["eof"] != true && l.last().is_some_and(|t| t.at >= since));
            out.extend(l.into_iter().filter(|t| t.slug == slug && t.at >= since));
            match more { Some(c) => next = format!("&cursor={}", enc(c)), None => return Ok(out) }
        }
        Err(Oops::Later)
    }
    async fn purse(&self) -> Said<(f64, f64)> {
        let v = self.ask(Rank::Read, "/v1/account/balances", "", None).await?;
        // Someone who never put money in has no dollars listed.
        let Some(b) = v["balances"].as_array().ok_or(Oops::Later)?.iter().find(|b| b["currency"] == "USD") else { return Ok((0.0, 0.0)) };
        Ok((num(&b["buyingPower"]).ok_or(Oops::Later)?, num(&b["openOrders"]).unwrap_or(0.0)))
    }
    async fn own(&self) -> Said<Vec<Own>> {
        let (mut out, mut next) = (vec![], String::new());
        for _ in 0..20 {
            let v = self.ask(Rank::Read, "/v1/portfolio/positions", &next, None).await?;
            for (slug, p) in v["positions"].as_object().ok_or(Oops::Later)? {
                let n = num(&p["netPositionDecimal"]).ok_or(Oops::Later)?;
                if n.abs() < 1e-6 { continue }
                let m = |k: &str| p["marketMetadata"][k].as_str().unwrap_or("").to_string();
                out.push(Own { of: Held { slug: slug.clone(), title: m("title"), pick: m("outcome"), long: n > 0.0, shares: n.abs(), cost: num(&p["cost"]).unwrap_or(0.0).abs() }, free: num(&p["qtyAvailableDecimal"]).map_or(n.abs(), |x| x.abs().min(n.abs())) });
            }
            match v["nextCursor"].as_str().filter(|c| !c.is_empty() && v["eof"] != true) { Some(c) => next = format!("cursor={}", enc(c)), None => return Ok(out) }
        }
        Err(Oops::Later)
    }
    pub async fn whole(&self) -> Said<Whole> { let (cash, tied) = self.purse().await?; Ok(Whole { cash, tied, held: self.own().await? }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::{ED25519, KeyPair, UnparsedPublicKey};
    fn send(long: bool, buy: bool, shares: f64, price: f64) -> Send { Send { key: "k".into(), slug: "aec-cbb-usc-iowa-2026-01-28".into(), long, buy, shares, price, life: Life::Now, human: true } }
    fn wire(s: &Send, tick: f64, step: f64) -> Value { let (s, p, n) = fit(s, tick, step).unwrap(); body(&s, p, n) }

    /// The table in the documentation: USC is the long side, Iowa the short one.
    #[test]
    fn the_four_ways_to_trade() {
        for (long, buy, intent, value) in [(true, true, "ORDER_INTENT_BUY_LONG", "0.83"), (true, false, "ORDER_INTENT_SELL_LONG", "0.83"), (false, true, "ORDER_INTENT_BUY_SHORT", "0.17"), (false, false, "ORDER_INTENT_SELL_SHORT", "0.17")] {
            let b = wire(&send(long, buy, 10.0, 0.83), 0.01, 0.01);
            assert_eq!((b["intent"].as_str(), b["price"]["value"].as_str(), b["quantity"].as_i64()), (Some(intent), Some(value), Some(10)));
        }
        // Buying the short side at 40¢.
        let b = wire(&send(false, true, 60.0, 0.40), 0.01, 0.01);
        assert_eq!((b["intent"].as_str(), b["price"]["value"].as_str()), (Some("ORDER_INTENT_BUY_SHORT"), Some("0.60")));
    }
    #[test]
    fn rounding_never_costs_the_customer() {
        // Side, buying, asked, sent to the exchange, and what the customer really pays or takes.
        for (long, buy, asked, sent, own) in [(true, true, 0.417, 410_000, 0.41), (true, false, 0.413, 420_000, 0.42), (false, true, 0.417, 590_000, 0.41), (false, false, 0.413, 580_000, 0.42)] {
            let (s, v, _) = fit(&send(long, buy, 10.0, asked), 0.01, 1.0).unwrap();
            assert_eq!(v, sent);
            assert!((s.price - own).abs() < 1e-9 && if buy { s.price <= asked } else { s.price >= asked });
        }
        let f = |sh, step| fit(&send(true, true, sh, 0.5), 0.01, step).map(|x| x.2);
        assert_eq!((f(12.999, 1.0), f(0.019, 0.01), f(12.9, 5.0), f(0.9, 1.0)), (Some(12_000_000), Some(10_000), Some(10_000_000), None));
        // Half cents where the market has them, and nothing outside 1¢ to 99¢.
        assert_eq!(fit(&send(false, true, 1.0, 0.4449), 0.005, 1.0).unwrap().1, 560_000);
        assert!(fit(&send(true, true, 1.0, 0.009), 0.01, 1.0).is_none() && fit(&send(false, true, 1.0, 0.995), 0.001, 1.0).is_none() && fit(&send(true, false, 1.0, 0.991), 0.01, 1.0).is_none());
        // Doing it twice changes nothing.
        let once = fit(&send(false, true, 33.337, 0.417), 0.01, 0.01).unwrap().0;
        assert_eq!(fit(&once, 0.01, 0.01).unwrap().0, once);
    }
    #[test]
    fn decimals_are_exact() {
        let b = wire(&send(true, true, 0.1 + 0.2, 0.1 + 0.2), 0.01, 0.01).to_string();
        assert!(b.contains(r#""value":"0.30""#) && b.contains(r#""quantity":0.3"#) && !b.contains("0.3000"), "{b}");
        let b = wire(&send(true, true, 60.97, 0.555), 0.005, 0.01).to_string();
        assert!(b.contains(r#""value":"0.555""#) && b.contains(r#""quantity":60.97"#), "{b}");
        for c in 1..100 { let v = wire(&send(false, true, 1.0, c as f64 / 100.0), 0.01, 1.0); assert_eq!(v["price"]["value"].as_str().unwrap(), format!("0.{:02}", 100 - c)) }
    }
    #[test]
    fn an_order_now_and_an_order_in_line() {
        let b = wire(&send(true, true, 5.0, 0.4), 0.01, 1.0);
        assert!(b["tif"] == "TIME_IN_FORCE_IMMEDIATE_OR_CANCEL" && b["synchronousExecution"] == true && b["manualOrderIndicator"] == "MANUAL_ORDER_INDICATOR_MANUAL" && b.get("participateDontInitiate").is_none());
        let b = wire(&Send { life: Life::Until(tempo::iso("2026-12-24T00:00:00Z").unwrap()), human: false, ..send(true, true, 5.0, 0.4) }, 0.01, 1.0);
        assert!(b["tif"] == "TIME_IN_FORCE_GOOD_TILL_DATE" && b["goodTillTime"] == "2026-12-24T00:00:00Z" && b["participateDontInitiate"] == true && b["manualOrderIndicator"] == "MANUAL_ORDER_INDICATOR_AUTOMATIC");
        assert_eq!(utc(tempo::iso("2028-02-29T23:59:58Z").unwrap()), "2028-02-29T23:59:58Z");
    }
    #[test]
    fn signatures_check_out() {
        let seed = [7u8; 32];
        // Polymarket gives 64 bytes, and the seed is the first half.
        let u = Us::with("0f0f0f0f-aaaa-bbbb-cccc-121212121212", &Secret::new(B64.encode([seed, [9u8; 32]].concat()))).unwrap();
        let public = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap().public_key().as_ref().to_vec();
        let sig = B64.decode(u.sign(1705420800000, "GET", "/v1/portfolio/positions")).unwrap();
        assert!(UnparsedPublicKey::new(&ED25519, &public).verify(b"1705420800000GET/v1/portfolio/positions", &sig).is_ok());
        assert!(UnparsedPublicKey::new(&ED25519, &public).verify(b"1705420800000POST/v1/portfolio/positions", &sig).is_err());
        assert!(Us::with("0f0f0f0f-aaaa", &Secret::new("short".into())).is_none() && Us::with("bad id\n", &Secret::new(B64.encode(seed))).is_none());
    }
    #[test]
    fn only_a_sure_no_is_a_no() {
        for (s, t) in [(500, ""), (502, "bad gateway"), (503, "maintenance"), (504, ""), (408, ""), (409, r#"{"code":"ABORTED"}"#), (302, ""), (400, r#"{"details":[{"reason":"ORDER_OUTCOME_UNKNOWN"}]}"#)] { assert_eq!(verdict(s, t, true), Oops::Unknown, "{s} {t}") }
        // The same trouble while only reading changes nothing.
        for s in [500, 503, 504, 408, 409] { assert_eq!(verdict(s, "", false), Oops::Later) }
        assert_eq!((verdict(401, "", true), verdict(429, "", true), verdict(400, "Order Processing Max Delay Exceeded", true)), (Oops::Key, Oops::Later, Oops::Later));
        assert!(matches!(verdict(400, "ORD_REJECT_REASON_INSUFFICIENT_CREDIT_LIMIT", true), Oops::No(w) if w.contains("enough money")));
        assert!(matches!(verdict(400, r#"{"reason":"POST_ONLY_WOULD_CROSS"}"#, true), Oops::No(w) if w.contains("already sells")));
        assert!(matches!(verdict(403, "", true), Oops::No(_)));
    }
    #[test]
    fn orders_come_back_in_the_customers_terms() {
        let o = |side: &str, state: &str, avg: &str| json!({ "id": "x1", "marketSlug": "aec-cbb-usc-iowa-2026-01-28", "side": side, "cumQuantity": "40", "avgPx": { "value": avg }, "state": state, "commissionNotionalTotalCollected": { "value": "0.67" } });
        // 40 shares of the short side bought at 40¢, which they write as 0.60.
        let s = read(&o("ASK", "ORDER_STATE_PARTIALLY_FILLED", "0.6000"), &send(false, true, 60.0, 0.41)).unwrap();
        assert_eq!((s.state, s.filled, s.usd, s.fee), (Where::Waiting, 40.0, 16.0, 0.67));
        assert_eq!(read(&o("BID", "ORDER_STATE_FILLED", "0.6000"), &send(false, false, 40.0, 0.39)).unwrap().usd, 16.0);
        assert_eq!(read(&o("BID", "ORDER_STATE_FILLED", "0.3900"), &send(true, true, 40.0, 0.41)).unwrap().usd, 15.6);
        // No average yet: assume the worst price agreed to. And another order is never mistaken for ours.
        assert_eq!(read(&o("BID", "ORDER_STATE_CANCELED", "0.0000"), &send(true, true, 40.0, 0.41)).unwrap().usd, 16.4);
        assert!(read(&o("ASK", "ORDER_STATE_NEW", "0"), &send(true, true, 40.0, 0.41)).is_none());
        for (a, b) in [("PENDING_NEW", Where::Sending), ("NEW", Where::Waiting), ("PENDING_CANCEL", Where::Waiting), ("SOMETHING_NEW", Where::Waiting), ("EXPIRED", Where::Over), ("REJECTED", Where::Refused(String::new()))] { assert_eq!(read(&o("BID", &format!("ORDER_STATE_{a}"), "0.39"), &send(true, true, 40.0, 0.41)).unwrap().state, b) }
        assert!(why(&json!({ "executions": [{ "type": "EXECUTION_TYPE_REJECTED", "orderRejectReason": "ORD_REJECT_REASON_EXCHANGE_CLOSED" }] })).unwrap().contains("closed") && why(&json!({ "id": "x" })).is_none());
    }
    #[tokio::test]
    async fn cancels_go_first_and_nobody_goes_too_fast() {
        let g = Gate::new(0.2);
        g.pass(Rank::Read).await;
        let (order, start) = (Mutex::new(vec![]), Instant::now());
        let go = |r: Rank, n: &'static str| { let (g, order) = (&g, &order); async move { g.pass(r).await; lock(order).push((n, start.elapsed())) } };
        tokio::join!(go(Rank::Read, "read"), go(Rank::Order, "order"), go(Rank::Cancel, "cancel"), go(Rank::Cancel, "cancel"));
        let l = lock(&order).clone();
        assert_eq!(l.iter().map(|x| x.0).collect::<Vec<_>>(), ["cancel", "cancel", "order", "read"]);
        assert!(l.windows(2).all(|w| w[1].1 - w[0].1 >= Duration::from_millis(21)), "{l:?}");
        // Someone who gives up doesn't hold the others back.
        let _ = tokio::time::timeout(Duration::from_millis(1), g.pass(Rank::Cancel)).await;
        tokio::time::timeout(Duration::from_millis(200), g.pass(Rank::Read)).await.unwrap();
        g.slow();
        let t = Instant::now();
        g.pass(Rank::Cancel).await;
        assert!(t.elapsed() >= Duration::from_millis(190));
    }
}
