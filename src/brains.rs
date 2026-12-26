//! The AI services a league can ask: where each one lives, which models it says it has, what they cost, and one question that can't cost more than was agreed.
//! A key goes only to the address it was given for. Nothing in here runs until someone puts a player like that in a league.
use crate::{league, makers::here, market::num, place, vault::{self, Secret}};
use reqwest::{Client, Url, redirect::Policy};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{sync::LazyLock, time::Duration};

/// `keys`: where someone makes a key. Empty: it needs none. `prices`: where people read its prices, when it doesn't tell programs.
pub struct Service { pub id: &'static str, pub name: &'static str, base: &'static str, pub keys: &'static str, pub prices: &'static str, pub about: &'static str }
/// Read in each one's documentation on December 25, 2026. Models and prices aren't in here, because a list like that is old the day after.
pub const SERVICES: [Service; 7] = [
    Service { id: "openrouter", name: "OpenRouter", base: "https://openrouter.ai/api/v1", keys: "https://openrouter.ai/settings/keys", prices: "", about: "One key for Claude, GPT, Gemini and hundreds more. Some models cost nothing, and it tells us what the others do." },
    Service { id: "ollama", name: "Ollama", base: "http://localhost:11434/v1", keys: "", prices: "", about: "Free models that run on this computer. No key, and nothing leaves it." },
    Service { id: "lmstudio", name: "LM Studio", base: "http://localhost:1234/v1", keys: "", prices: "", about: "The same idea with another program. Turn its server on first." },
    Service { id: "anthropic", name: "Anthropic", base: "https://api.anthropic.com/v1", keys: "https://platform.claude.com/docs/en/get-api-key", prices: "https://platform.claude.com/docs/en/about-claude/pricing", about: "Claude from the source. Max, Ultra and Team plans come with monthly credit for this, so it may already be paid for." },
    Service { id: "openai", name: "OpenAI", base: "https://api.openai.com/v1", keys: "https://platform.openai.com/api-keys", prices: "https://developers.openai.com/api/docs/pricing", about: "GPT from the source. A ChatGPT plan doesn’t pay for it: this is billed apart." },
    Service { id: "google", name: "Google", base: "https://generativelanguage.googleapis.com/v1beta/openai", keys: "https://aistudio.google.com/apikey", prices: "https://aistudio.google.com/docs/pricing", about: "Gemini from the source. Some models have a free tier, with limits." },
    Service { id: "other", name: "Another address", base: "", keys: "", prices: "", about: "A script of yours, or any service that answers like OpenAI’s." },
];
pub fn service(id: &str) -> Option<&'static Service> { SERVICES.iter().find(|s| s.id == id) }
impl Service {
    /// It runs right here and costs nothing.
    pub fn free(&self) -> bool { self.base.starts_with("http://localhost") }
    /// It shows its models to anyone, without a key.
    pub fn lists(&self) -> bool { self.free() || self.id == "openrouter" }
    /// Its prices come from the person, off the service's own page.
    pub fn typed(&self) -> bool { !self.free() && self.id != "openrouter" }
    #[cfg(not(feature = "rehearsal"))]
    pub fn base(&self) -> String { self.base.into() }
    /// A rehearsal has made-up services, all on this computer.
    #[cfg(feature = "rehearsal")]
    pub fn base(&self) -> String { if self.base.is_empty() { return String::new() } let at = std::env::var("MINDS").unwrap_or("http://127.0.0.1:9".into()); assert!(at.starts_with("http://127.0.0.1:"), "MINDS has to be on this computer"); format!("{at}/{}", self.id) }
}
/// An address someone typed: a program on this computer, or a server over https. Pasting the whole address of the chat works too.
pub fn address(url: &str) -> Result<String, String> {
    let u = Url::parse(url.trim()).ok().filter(|u| u.as_str().len() <= 300 && u.host_str().is_some()).ok_or("That isn’t an address. It looks like http://localhost:9000/v1.")?;
    if !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() { return Err("Only the address, without a name, a password or anything after a question mark. A key has its own box.".into()) }
    if !(here(&u) && ["http", "https"].contains(&u.scheme()) || u.scheme() == "https" && !cfg!(feature = "rehearsal")) { return Err("A service on another computer needs an address that starts with https.".into()) }
    Ok(u.as_str().trim_end_matches('/').trim_end_matches("/chat/completions").trim_end_matches('/').into())
}

/* ---------- keys ---------- */
/// What's in the password store: the key, and the only address it may go to.
#[derive(Serialize, Deserialize)]
struct Kept { to: String, key: String }
/// The key's name in the password store. One for each service, and one for each address someone typed.
fn slot(service: &str, base: &str) -> String { if service == "other" { format!("league-other-{}", &league::seal("", &league::Card { day: base.into(), at: 0, until: 0, games: vec![], answers: vec![] })[..12]) } else { format!("league-{service}") } }
pub async fn keep(service: &str, base: &str, key: &Secret) -> Result<(), String> { vault::put(&slot(service, base), Secret::new(serde_json::to_string(&Kept { to: base.into(), key: key.show().trim().into() }).unwrap_or_default())).await }
/// Ok(None): there's none for this address.
pub async fn key(service: &str, base: &str) -> Result<Option<Secret>, String> { Ok(vault::get(&slot(service, base)).await?.and_then(|s| serde_json::from_str::<Kept>(s.show()).ok()).filter(|k| k.to == base).map(|k| Secret::new(k.key))) }
pub async fn forget(service: &str, base: &str) -> Result<(), String> { vault::drop(&slot(service, base)).await }

/* ---------- models ---------- */
/// Dollars for a million tokens, what goes in and what comes out.
pub type Price = (f64, f64);
#[derive(Clone, Debug, PartialEq)]
pub struct Model { pub id: String, pub name: String, /* None: the service doesn't say */ pub price: Option<Price>, /* dollars for each question, on top */ pub each: f64, /* it can be held to a shape */ pub json: bool, /* it can be told to think briefly */ pub brief: bool }
/// What a service says it has, in its own order. Names are text from outside, and only ever that.
fn models(service: &str, v: &Value) -> Vec<Model> {
    let has = |m: &Value, k: &str| m["supported_parameters"].as_array().is_some_and(|l| l.iter().any(|x| x == k));
    v["data"].as_array().into_iter().flatten().take(5000).filter_map(|m| {
        let id = m["id"].as_str().map(str::trim).filter(|s| !s.is_empty() && s.len() <= 200 && !s.chars().any(char::is_control))?;
        let id = id.strip_prefix("models/").filter(|_| service == "google").unwrap_or(id);
        let name = league::trim(m["display_name"].as_str().or(m["name"].as_str()).unwrap_or(id), 60);
        // OpenRouter puts the maker in front: “Anthropic: Claude Opus”.
        let name = name.split_once(": ").map_or(name.clone(), |x| x.1.into());
        let (mut price, mut each) = (None, 0.0);
        if service == "openrouter" {
            let writes = m["architecture"]["output_modalities"].as_array().is_none_or(|l| l.iter().any(|x| x == "text"));
            let p = |k: &str| num(&m["pricing"][k]);
            let (i, o) = (p("prompt")?, p("completion")?.max(p("internal_reasoning").unwrap_or(0.0)));
            // Below zero means that it depends, and then nobody can promise a limit.
            if !writes || i < 0.0 || o < 0.0 { return None }
            (price, each) = (Some((i * 1e6, o * 1e6)), p("request").unwrap_or(0.0).max(0.0));
        }
        // These don't chat.
        if ["embed", "whisper", "tts", "dall-e", "image", "moderation", "realtime", "transcribe", "audio", "sora", "veo", "imagen", "aqa"].iter().any(|x| service != "openrouter" && id.to_lowercase().contains(x)) || m["lifecycle"] == "retired" { return None }
        let (json, brief) = match service { "openrouter" => (has(m, "structured_outputs"), has(m, "reasoning")), "anthropic" => (m["capabilities"]["structured_outputs"]["supported"] != false, m["capabilities"]["effort"]["supported"] == true), "other" => (false, false), _ => (true, false) };
        Some(Model { id: id.into(), name, price, each, json, brief })
    }).collect()
}

/* ---------- one player's line ---------- */
/// Whom to ask for a player, and at what price. It has no key in it, only whether there is one. `base`: just for an address someone typed. The others are in the program, so a changed file can't send a key somewhere else.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Line { pub service: String, #[serde(default, skip_serializing_if = "String::is_empty")] pub base: String, pub model: String, pub price: Price, #[serde(default)] pub each: f64, #[serde(default)] pub json: bool, #[serde(default)] pub brief: bool, #[serde(default)] pub keyed: bool }
/// The most tokens an answer can have, thinking included.
const ROOM: u32 = 8000;
/// A sheet with ten games and our words around it, in bytes. Only to say beforehand what a day costs.
pub const TYPICAL: usize = 5200;
/// Who sends the bill when someone typed the address, and the same in the middle of a sentence.
const OTHER: &str = "The service";
pub fn mid(who: &str) -> &str { if who == OTHER { "the service" } else { who } }
/// Dollars in millionths, and never less than it is.
pub fn micro(usd: f64) -> u64 { (usd * 1e6 - 1e-6).ceil().max(0.0) as u64 }
impl Line {
    pub fn at(&self) -> String { if self.service == "other" { self.base.clone() } else { service(&self.service).map_or(String::new(), |s| s.base()) } }
    /// Who sends the bill.
    pub fn who(&self) -> &'static str { service(&self.service).filter(|s| s.id != "other").map_or(OTHER, |s| s.name) }
    /// It runs on this computer, where two at a time would only slow each other down.
    pub fn near(&self) -> bool { Url::parse(&self.at()).is_ok_and(|u| here(&u)) && service(&self.service).is_some_and(|s| s.free() || s.id == "other") }
    pub fn free(&self) -> bool { self.price == (0.0, 0.0) && self.each == 0.0 }
    /// The most one question can cost, in millionths of a dollar. A token is never less than a byte, and services add some words of their own.
    pub fn most(&self, bytes: usize) -> u64 { if self.free() { 0 } else { micro(self.each + ((bytes + 2000) as f64 * self.price.0 + ROOM as f64 * self.price.1) / 1e6) } }
    /// Claude can say by itself that an answer isn't in the form we asked for. Only then is a player asked again after an answer that costs something, and only once.
    pub fn again(&self) -> bool { self.json && (self.native() || self.service == "openrouter" && self.model.contains("anthropic/")) }
    /// The most a day can cost, with that second question in it.
    pub fn day(&self, bytes: usize) -> u64 { self.most(bytes) * if self.again() { 2 } else { 1 } }
    /// What it usually costs: about 3 bytes to a token, and a short think.
    pub fn usual(&self, bytes: usize) -> u64 { micro(self.each + ((bytes as f64 / 3.0 + 300.0) * self.price.0 + 2500.0 * self.price.1) / 1e6) }
    fn native(&self) -> bool { self.service == "anthropic" }
}

/* ---------- asking ---------- */
/// Why there's no answer, in our words. What the service wrote stays out of it, because some repeat part of the key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault { Key, Funds, /* full, or too many questions. It didn't do anything */ Busy, /* OpenRouter found nobody who sells it at this price. It didn't do anything either */ Nobody, /* it doesn't have that model */ Gone, Late, Away, /* it ran out of room */ Cut, /* it says itself that its answer isn't in the form we asked for */ Shape, Refused, Odd(u16) }
impl Fault {
    pub fn says(self, who: &str) -> String { match self {
        Fault::Key => format!("{who} didn’t take the key."), Fault::Funds => format!("The account at {} is out of money.", mid(who)), Fault::Busy => format!("{who} was too busy."), Fault::Nobody => format!("Nobody at {who} offered this model at its price."), Fault::Gone => format!("{who} doesn’t have this model, or not for this key."), Fault::Late => "It didn’t answer in time.".into(),
        Fault::Away => format!("We couldn’t reach {}.", mid(who)), Fault::Cut => "It ran out of room before it finished.".into(), Fault::Shape => "It didn’t answer in the form we asked for.".into(), Fault::Refused => "It didn’t want to play.".into(), Fault::Odd(200) => format!("{who} answered something we can’t read."), Fault::Odd(s) => format!("{who} answered with an error, number {s}."),
    } }
}
/// What an answer cost. Unsaid: the service may have charged and didn't say, so it counts as the most it can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bill { Nothing, Cost(f64), Unsaid }
impl Bill {
    /// Together with an answer that was thrown away, in dollars. Unsaid stays unsaid, because what was put aside for it has the first one in it.
    pub fn and(self, first: f64) -> Bill { match self { Bill::Nothing if first > 0.0 => Bill::Cost(first), Bill::Cost(c) => Bill::Cost(c + first), b => b } }
}

// Through whatever the computer uses to get out, and straight to what's on this computer.
fn client(near: bool) -> Client { let b = Client::builder().connect_timeout(Duration::from_secs(10)).redirect(Policy::none()).user_agent(place::AGENT); if near { b.no_proxy() } else { b }.build().expect("could not start") }
static FAR: LazyLock<Client> = LazyLock::new(|| client(false));
static NEAR: LazyLock<Client> = LazyLock::new(|| client(true));
/// One request. The key goes along only when its address and this one are the same.
async fn call(native: bool, base: &str, path: &str, key: Option<&Secret>, body: Option<&Value>, most: usize, wait: Duration) -> Result<(u16, Vec<u8>), Fault> {
    let url = Url::parse(&format!("{base}{path}")).map_err(|_| Fault::Away)?;
    let http: &Client = if here(&url) { &NEAR } else { &FAR };
    let mut r = if let Some(b) = body { http.post(url).json(b) } else { http.get(url) }.timeout(wait);
    if let Some(k) = key { r = r.bearer_auth(k.show()) }
    if native { r = r.header("anthropic-version", "2026-10-21") }
    let fail = |e: reqwest::Error| if e.is_timeout() && !e.is_connect() { Fault::Late } else { Fault::Away };
    let mut r = r.send().await.map_err(fail)?;
    let (s, mut b) = (r.status().as_u16(), vec![]);
    while let Some(x) = r.chunk().await.map_err(fail)? { b.extend_from_slice(&x); if b.len() > most { return Err(Fault::Odd(200)) } }
    Ok((s, b))
}
fn fault(status: u16) -> Option<Fault> { match status { 200..=299 => None, 401 | 403 => Some(Fault::Key), 402 => Some(Fault::Funds), 404 => Some(Fault::Gone), 408 | 504 => Some(Fault::Late), 429 | 503 | 529 => Some(Fault::Busy), s => Some(Fault::Odd(s)) } }
/// Which models it has. This costs nothing, and it's how a new key is tried.
pub async fn look(service: &str, base: &str, key: Option<&Secret>) -> Result<Vec<Model>, Fault> {
    let (native, wait) = (service == "anthropic", Duration::from_secs(20));
    // OpenRouter shows its models to anyone, so a key has to be tried somewhere else.
    if service == "openrouter" && key.is_some() { let (s, _) = call(false, base, "/key", key, None, 1 << 20, wait).await?; if let Some(f) = fault(s) { return Err(f) } }
    let (s, b) = call(native, base, match service { "openrouter" => "/models?sort=most-popular", "anthropic" => "/models?limit=1000", _ => "/models" }, key, None, 16 << 20, wait).await?;
    if let Some(f) = fault(s) { return Err(f) }
    Ok(models(service, &serde_json::from_slice(&b).map_err(|_| Fault::Odd(200))?))
}
/// The question, the way this service wants it. There are no tools in it, so all a model can do is write.
fn body(l: &Line, sheet: &str) -> Value {
    if l.native() {
        let mut b = json!({ "model": l.model, "max_tokens": ROOM, "system": league::ASK, "messages": [{ "role": "user", "content": sheet }] });
        if l.json { b["output_config"]["format"] = json!({ "type": "json_schema", "schema": league::shape() }) }
        if l.brief { b["output_config"]["effort"] = json!("low") }
        return b
    }
    let mut b = json!({ "model": l.model, "stream": false, "messages": [{ "role": "system", "content": league::ASK }, { "role": "user", "content": sheet }] });
    // OpenAI's thinking models turn the old name down, and everyone else knows it.
    b[if l.service == "openai" { "max_completion_tokens" } else { "max_tokens" }] = json!(ROOM);
    if l.json { b["response_format"] = json!({ "type": "json_schema", "json_schema": { "name": "picks", "strict": true, "schema": league::shape() } }) }
    match l.service.as_str() {
        // It refuses the question itself when nobody sells at this price anymore. A hair more, or the way they round could turn down the price itself.
        "openrouter" => { let top = |p: f64| (p * 1_000_001.0).ceil() / 1e6; b["provider"] = json!({ "max_price": { "prompt": top(l.price.0), "completion": top(l.price.1) }, "require_parameters": true }); if l.brief { b["reasoning"] = json!({ "effort": "low" }) } }
        "openai" => b["store"] = json!(false),
        _ => {}
    }
    b
}
/// Claude's word for an answer that doesn't have the shape we asked for. It comes with a bill and with status 200, and there can be half an answer in it.
const UNFIT: &str = "schema_enforcement_failed";
/// What came back, and what it cost. `v`: Null when it isn't JSON.
fn hear(l: &Line, status: u16, v: &Value) -> (Result<String, Fault>, Bill) {
    let u = &v["usage"];
    let n = |k: &str| u[k].as_f64().filter(|x| x.is_finite() && *x >= 0.0);
    let tokens = if l.native() {
        n("input_tokens").zip(n("output_tokens")).map(|(i, o)| (i + n("cache_creation_input_tokens").unwrap_or(0.0) * 2.0 + n("cache_read_input_tokens").unwrap_or(0.0), o))
    } else {
        // Google leaves the thinking out of what it wrote, and has it in the total.
        n("prompt_tokens").zip(n("completion_tokens")).map(|(i, o)| (i, o.max(n("total_tokens").unwrap_or(0.0) - i)))
    };
    let said = n("cost").filter(|_| l.service == "openrouter");
    let bill = match (said, tokens) { _ if l.free() && said.is_none_or(|c| c == 0.0) => Bill::Nothing, (Some(c), _) => Bill::Cost(c), (_, Some((i, o))) => Bill::Cost(l.each + (i * l.price.0 + o * l.price.1) / 1e6), _ => Bill::Unsaid };
    // OpenRouter's own meaning of 503 is that no provider fits.
    if let Some(f) = if status == 503 && l.service == "openrouter" { Some(Fault::Nobody) } else { fault(status) } { return (Err(f), match f { Fault::Key | Fault::Funds | Fault::Busy | Fault::Nobody | Fault::Gone | Fault::Odd(400..=499) => Bill::Nothing, _ => bill }) }
    let c = &v["choices"][0];
    // An error can come inside an answer that says all is well.
    if let Some(s) = [&v["error"]["code"], &c["error"]["code"]].iter().find_map(|x| x.as_u64()) { return (Err(fault(s as u16).unwrap_or(Fault::Odd(200))), bill) }
    let parts = |v: &Value| v.as_array().map(|l| l.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"));
    let (text, end) = if l.native() { (parts(&v["content"]), v["stop_reason"].as_str()) } else { let m = &c["message"]["content"]; (m.as_str().map(String::from).or_else(|| parts(m)), c["finish_reason"].as_str()) };
    let text = text.filter(|t| !t.trim().is_empty());
    // OpenRouter has its own words for the end, and next to them the model's.
    let end = c["native_finish_reason"].as_str().filter(|x| *x == UNFIT).or(end);
    (match (text, end) {
        // Nobody reads what's in one of these. A first try inside it could pass for the last word.
        (_, Some(UNFIT)) => Err(Fault::Shape), (_, Some("max_tokens" | "length" | "model_context_window_exceeded")) => Err(Fault::Cut),
        (_, Some("refusal" | "content_filter")) => Err(Fault::Refused), (None, _) if c["message"]["refusal"].is_string() => Err(Fault::Refused),
        // Claude's is whole only when it says that it's done. Not everyone who answers like OpenAI says how it ended.
        (Some(t), e) if !l.native() || e == Some("end_turn") => Ok(t), _ => Err(Fault::Odd(200)),
    }, bill)
}
/// Ask once. If the connection breaks or it takes too long, it may still have been charged, and the bill says so.
pub async fn ask(l: &Line, key: Option<&Secret>, sheet: &str, wait: Duration) -> (Result<String, Fault>, Bill) {
    match call(l.native(), &l.at(), if l.native() { "/messages" } else { "/chat/completions" }, key, Some(&body(l, sheet)), 2 << 20, wait).await {
        Ok((s, b)) => hear(l, s, &serde_json::from_slice(&b).unwrap_or_default()),
        Err(f) => (Err(f), if l.free() { Bill::Nothing } else { Bill::Unsaid }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(service: &str, price: Price) -> Line { Line { service: service.into(), base: String::new(), model: "x/y".into(), price, each: 0.0, json: true, brief: true, keyed: false } }
    #[test]
    fn where_a_service_can_live() {
        for (u, x) in [("http://localhost:9000/v1/", "http://localhost:9000/v1"), (" http://127.0.0.1:9000/v1/chat/completions ", "http://127.0.0.1:9000/v1"), ("http://[::1]:9000", "http://[::1]:9000")] { assert_eq!(address(u).as_deref(), Ok(x)) }
        for u in ["", "localhost:9000", "http://example.com/v1", "http://127.0.0.1.example.com/v1", "http://192.168.1.5/v1", "file:///etc/passwd", "https://me:secret@example.com/v1", "http://localhost:9000/v1?key=abc", "http://localhost:9000/v1#x", "javascript:alert(1)"] { assert!(address(u).is_err(), "{u}") }
        assert_eq!(address("https://example.com/v1").is_ok(), cfg!(not(feature = "rehearsal")));
        assert!(SERVICES.iter().all(|s| s.base.is_empty() || s.base.starts_with("https://") || s.free()));
    }
    #[test]
    fn a_service_says_what_it_has_and_costs() {
        let v = json!({ "data": [
            { "id": "anthropic/claude-x", "name": "Anthropic: Claude X", "architecture": { "output_modalities": ["text"] }, "pricing": { "prompt": "0.000004", "completion": "0.00002", "request": "0" }, "supported_parameters": ["structured_outputs", "reasoning", "max_tokens"] },
            { "id": "free/one:free", "name": "Free: One", "pricing": { "prompt": "0", "completion": "0" } },
            { "id": "openrouter/auto", "name": "Auto", "pricing": { "prompt": "-1", "completion": "-1" } }, { "id": "paints", "name": "P", "architecture": { "output_modalities": ["image"] }, "pricing": { "prompt": "1", "completion": "1" } }, { "id": "no-price", "name": "N" }, { "id": "bad\nid", "pricing": { "prompt": "0", "completion": "0" } }, 7 ] });
        let l = models("openrouter", &v);
        assert_eq!(l.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["anthropic/claude-x", "free/one:free"]);
        assert!(l[0].name == "Claude X" && l[0].price.is_some_and(|p| (p.0 - 4.0).abs() < 1e-9 && (p.1 - 20.0).abs() < 1e-9) && l[0].json && l[0].brief && !l[1].json && l[1].price == Some((0.0, 0.0)));
        let l = models("google", &json!({ "data": [{ "id": "models/gemini-9" }, { "id": "models/gemini-embedding-1" }] }));
        assert!(l.len() == 1 && l[0].id == "gemini-9" && l[0].price.is_none());
        assert!(models("openai", &json!({ "error": "x" })).is_empty() && models("other", &json!([])).is_empty());
    }
    #[test]
    fn every_service_gets_its_question_its_own_way() {
        let b = body(&line("openrouter", (4.0, 20.0)), "SHEET");
        assert_eq!((b["provider"]["max_price"].clone(), b["reasoning"]["effort"].clone(), b["max_tokens"].clone()), (json!({ "prompt": 4.000004, "completion": 20.00002 }), json!("low"), json!(ROOM)));
        // Whichever way they compare it with their own price, that price fits. Free stays free.
        for c in 0..=20_000 {
            let each: f64 = format!("{:.12}", c as f64 / 1e8).parse().unwrap();
            let top = body(&line("openrouter", (each * 1e6, 0.0)), "")["provider"]["max_price"]["prompt"].as_f64().unwrap();
            assert!(each * 1e6 <= top && each <= top / 1e6 && top <= each * 1e6 * 1.001 && (c > 0 || top == 0.0), "{each} {top}");
        }
        let b = body(&line("anthropic", (4.0, 20.0)), "SHEET");
        assert!(b["output_config"]["format"]["schema"].is_object() && b["system"] == league::ASK && b["messages"][0]["content"] == "SHEET" && b.get("temperature").is_none());
        let b = body(&line("openai", (1.0, 5.0)), "SHEET");
        assert!(b["max_completion_tokens"] == ROOM && b.get("max_tokens").is_none() && b["store"] == false);
        // Nobody gets tools, and none of them hears about a key.
        for s in &SERVICES { let t = body(&line(s.id, (1.0, 1.0)), "SHEET").to_string(); assert!(!t.contains("tool") && !t.to_lowercase().contains("key"), "{}", s.id) }
    }
    #[test]
    fn a_bill_is_read_and_never_guessed_too_low() {
        let (l, ok) = (line("openrouter", (4.0, 20.0)), json!({ "message": { "content": "hi" }, "finish_reason": "stop" }));
        let h = |l: &Line, v: Value| hear(l, 200, &v);
        assert_eq!(h(&l, json!({ "choices": [ok], "usage": { "prompt_tokens": 1000, "completion_tokens": 500, "cost": 0.0123 } })), (Ok("hi".into()), Bill::Cost(0.0123)));
        // Only OpenRouter gets to say the cost itself. A strange number isn't one.
        let g = line("google", (4.0, 20.0));
        assert_eq!(h(&g, json!({ "choices": [ok], "usage": { "prompt_tokens": 1000, "completion_tokens": 100, "total_tokens": 1500, "cost": 0 } })).1, Bill::Cost(0.014));
        assert_eq!(h(&g, json!({ "choices": [ok], "usage": { "prompt_tokens": -1, "completion_tokens": 100 } })).1, Bill::Unsaid);
        assert_eq!(h(&l, json!({ "choices": [ok] })).1, Bill::Unsaid);
        // A free model that sends a bill all the same.
        assert_eq!((h(&line("openrouter", (0.0, 0.0)), json!({ "choices": [ok], "usage": { "cost": 3 } })).1, h(&line("ollama", (0.0, 0.0)), json!({ "choices": [ok] })).1), (Bill::Cost(3.0), Bill::Nothing));
        let a = line("anthropic", (4.0, 20.0));
        assert_eq!(h(&a, json!({ "content": [{ "type": "thinking", "thinking": "hm" }, { "type": "text", "text": "hi" }], "stop_reason": "end_turn", "usage": { "input_tokens": 1000, "output_tokens": 500 } })), (Ok("hi".into()), Bill::Cost(0.014)));
        assert_eq!(h(&a, json!({ "content": [], "stop_reason": "refusal", "usage": { "input_tokens": 0, "output_tokens": 0 } })).0, Err(Fault::Refused));
        // At most: every byte a token, all the room used, and what the usual costs is far under it.
        assert!(l.most(5200) == 7200 * 4 + 8000 * 20 && l.usual(5200) < l.most(5200) / 2 && line("ollama", (0.0, 0.0)).most(5200) == 0);
        assert_eq!((micro(0.0), micro(0.000_000_1), micro(0.0123), micro(-1.0)), (0, 1, 12_300, 0));
    }
    #[test]
    fn what_goes_wrong_is_said_in_our_words() {
        let l = line("openrouter", (4.0, 20.0));
        let secret = json!({ "error": { "message": "Incorrect API key provided: sk-abc", "code": 401 } });
        for (s, f, b) in [(401, Fault::Key, Bill::Nothing), (402, Fault::Funds, Bill::Nothing), (404, Fault::Gone, Bill::Nothing), (429, Fault::Busy, Bill::Nothing), (503, Fault::Nobody, Bill::Nothing), (400, Fault::Odd(400), Bill::Nothing), (500, Fault::Odd(500), Bill::Unsaid), (504, Fault::Late, Bill::Unsaid), (302, Fault::Odd(302), Bill::Unsaid)] {
            let (r, bill) = hear(&l, s, &secret);
            assert_eq!((r.clone(), bill), (Err(f), b), "{s}");
            assert!(!r.unwrap_err().says("OpenRouter").contains("sk-"));
        }
        assert_eq!(hear(&line("openai", (4.0, 20.0)), 503, &secret).0, Err(Fault::Busy));
        assert_eq!((Fault::Away.says(line("other", (0.0, 0.0)).who()), Fault::Key.says("The service")), ("We couldn’t reach the service.".into(), "The service didn’t take the key.".into()));
        assert_eq!(hear(&l, 200, &secret), (Err(Fault::Key), Bill::Unsaid));
        assert_eq!(hear(&l, 200, &json!({ "choices": [{ "message": { "content": "" }, "finish_reason": "length" }], "usage": { "cost": 0.16 } })), (Err(Fault::Cut), Bill::Cost(0.16)));
        assert_eq!(hear(&l, 200, &Value::Null).0, Err(Fault::Odd(200)));
    }
    #[test]
    fn half_an_answer_is_thrown_away_and_paid_for() {
        // A whole object with picks in it, and then one that stops in the middle: whoever reads this finds picks.
        const HALF: &str = r#"{"picks":[{"game":1,"team":"Hornets","chance":47,"why":"A first try."}]} {"picks":[{"game":1,"team":"Mag"#;
        assert!(league::read(HALF, &league::example()).is_some_and(|l| l.len() == 1));
        let (a, bill) = (line("anthropic", (4.0, 20.0)), json!({ "input_tokens": 1000, "output_tokens": 500 }));
        let end = |l: &Line, content: Value, stop: &str| hear(l, 200, &json!({ "content": content, "stop_reason": stop, "usage": bill }));
        let half = json!([{ "type": "thinking", "thinking": "hm" }, { "type": "text", "text": HALF }]);
        for c in [half.clone(), json!([])] { assert_eq!(end(&a, c, UNFIT), (Err(Fault::Shape), Bill::Cost(0.014))) }
        for (stop, f) in [("max_tokens", Fault::Cut), ("model_context_window_exceeded", Fault::Cut), ("refusal", Fault::Refused), ("pause_turn", Fault::Odd(200)), ("something new", Fault::Odd(200))] { assert_eq!(end(&a, half.clone(), stop), (Err(f), Bill::Cost(0.014)), "{stop}") }
        assert!(end(&a, half, "end_turn").0.is_ok());
        // Through OpenRouter, whatever it calls that itself, and from the others.
        let o = |l: &Line, c: Value| hear(l, 200, &json!({ "choices": [c], "usage": { "cost": 0.02 } })).0;
        let or = Line { model: "anthropic/claude-x".into(), ..line("openrouter", (4.0, 20.0)) };
        for its in ["stop", "length", "error"] { assert_eq!(o(&or, json!({ "message": { "content": HALF }, "finish_reason": its, "native_finish_reason": UNFIT })), Err(Fault::Shape), "{its}") }
        assert_eq!(o(&line("ollama", (0.0, 0.0)), json!({ "message": { "content": HALF }, "finish_reason": "length" })), Err(Fault::Cut));
        for c in [json!({ "message": { "content": "hi" } }), json!({ "message": { "content": "hi" }, "finish_reason": "stop", "native_finish_reason": "end_turn" })] { assert_eq!(o(&or, c), Ok("hi".into())) }
        // Only Claude has a second question in its day, and only when it was asked for a shape.
        assert!(a.again() && or.again() && a.day(5200) == 2 * a.most(5200) && !Line { json: false, ..a.clone() }.again());
        for s in ["openrouter", "openai", "google", "other"] { let l = line(s, (4.0, 20.0)); assert!(!l.again() && l.day(5200) == l.most(5200), "{s}") }
        assert_eq!([Bill::Nothing, Bill::Cost(0.5), Bill::Unsaid].map(|b| b.and(0.25)), [Bill::Cost(0.25), Bill::Cost(0.75), Bill::Unsaid]);
        assert_eq!((Bill::Nothing.and(0.0), Fault::Shape.says("Anthropic")), (Bill::Nothing, "It didn’t answer in the form we asked for.".into()));
    }
    #[test]
    fn a_key_has_a_place_of_its_own_for_each_address() {
        assert_eq!(slot("openrouter", "https://openrouter.ai/api/v1"), "league-openrouter");
        let (a, b) = (slot("other", "http://localhost:1/v1"), slot("other", "http://localhost:2/v1"));
        assert!(a != b && a.len() == 25 && a.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'), "{a}");
    }
}
