//! Willcall for your own computer. It opens in a window of its own or in your browser, keeps your Polymarket US key in this computer's password store,
//! and sends the orders you confirm. There's a practice account with made-up money, and `willcall mcp` connects your agents.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod agents;
mod alerts;
mod exchange;
mod house;
mod lab;
mod makers;
mod market;
mod notebook;
mod office;
mod orders;
mod pages;
mod passkey;
mod place;
mod players;
mod polymarket;
mod practice;
mod results;
mod scores;
mod start;
mod states;
mod time;
mod vault;
mod welcome;
mod window;
// Only the real password store needs it.
#[cfg(feature = "rehearsal")]
use keyring as _;
use axum::{Json, Router, extract::{Request, State}, http::{HeaderMap, HeaderValue, StatusCode, header}, middleware::{self, Next}, response::{IntoResponse, Response}, routing::{get, post}};
use office::{App, Local, Office};
use serde_json::{Value, json};

/// What our page may load and run: only what comes with the app, and team logos are left out.
const RULES: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
/// A page on the internet can make a browser call this computer by another name. So only our own names get an answer.
async fn guard(r: Request, next: Next) -> Response {
    let host = r.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    let port = place::port();
    if host != format!("localhost:{port}") && host != format!("127.0.0.1:{port}") { return (StatusCode::MISDIRECTED_REQUEST, "Not here.").into_response() }
    let mut r = next.run(r).await;
    for (k, v) in [(header::CONTENT_SECURITY_POLICY, RULES), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::REFERRER_POLICY, "no-referrer"), (header::CACHE_CONTROL, "no-store")] { r.headers_mut().insert(k, HeaderValue::from_static(v)); }
    r
}
/// A second start of the app asks the first one for a way in.
async fn launch(State(e): State<App>, h: HeaderMap) -> Response {
    let key = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
    if h.contains_key(header::ORIGIN) || h.contains_key("sec-fetch-site") || aws_lc_rs::constant_time::verify_slices_are_equal(key.as_bytes(), market::lock(&e.local).launch.as_bytes()).is_err() { return StatusCode::FORBIDDEN.into_response() }
    Json(json!({ "go": way_in(&e) })).into_response()
}
fn way_in(e: &App) -> String { format!("{}/open?t={}", place::site(), e.ticket()) }
/// Is the program at our address another copy of Willcall?
async fn already() -> Option<String> {
    let l: Local = office::read("local.json").ok()??;
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).no_proxy().build().ok()?;
    let v: Value = http.post(format!("http://127.0.0.1:{}/launch", place::port())).bearer_auth(l.launch).send().await.ok()?.json().await.ok()?;
    v["go"].as_str().filter(|u| u.starts_with(&place::site())).map(Into::into)
}
async fn ended() {
    #[cfg(unix)]
    { let mut t = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals"); tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = t.recv() => {} } }
    #[cfg(not(unix))]
    { let _ = tokio::signal::ctrl_c().await; }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |x: &str| args.iter().any(|a| a == x);
    if has("mcp") { return agents::stdio(args.iter().position(|a| a == "--as").map(|i| args.get(i + 1).cloned().unwrap_or_default())).await }
    if args.first().is_some_and(|a| a == "try-maker") { window::terminal(); std::process::exit(lab::run(&args[1..]).await) }
    if has("--version") { window::terminal(); return println!("willcall {}", env!("CARGO_PKG_VERSION")) }
    if args.iter().any(|a| !["--quiet", "--practice", "--browser"].contains(&a.as_str())) { window::terminal(); return println!("willcall             open the app\nwillcall --practice  open it with made-up money{}\nwillcall --browser   open it in a tab of your browser\nwillcall --quiet     start it without opening anything\nwillcall mcp         connect an agent, over stdin and stdout\n             --as name: the one with an account of its own by that name\nwillcall try-maker   try a maker on made-up games", if place::OPEN { "" } else { ", which is all this version has" }) }
    let (quiet, show) = (has("--quiet"), |url: &str| window::show(url, has("--browser")));
    // Our address is also what keeps two copies from working on one account.
    let l = match tokio::net::TcpListener::bind(("127.0.0.1", place::port())).await {
        Ok(l) => l,
        Err(_) => match already().await { Some(url) => { if !quiet { show(&url) } return } None => { window::trouble("Willcall can’t open", &format!("Another program on this computer is using port {}, the one Willcall needs.\nIf someone else is logged in here with Willcall open, ask them to quit it. If not, restart the computer and open Willcall before anything else.", place::port()), quiet); std::process::exit(1) } },
    };
    let e = match Office::open() { Ok(e) => e, Err(x) => { window::trouble("Willcall can’t open", &format!("It couldn’t use its own files, and left them as they are.\n{x}\nIf that says permission or access denied, make sure you can write in that folder. If the disk is full, make some room. If the file is broken, move it somewhere else and open Willcall again: that part starts over."), quiet); std::process::exit(1) } };
    e.start();
    if place::practice() { notebook::start(&e); alerts::start(&e) }
    let app = Router::new().route("/", get(pages::home)).route("/open", get(pages::open)).route("/markets", get(pages::markets)).route("/market/{cat}/{event}/{slug}", get(pages::market)).route("/confirm/{token}", get(pages::confirm)).route("/agents", get(pages::connect)).route("/makers", get(pages::makers)).route("/ui/{file}", get(pages::file))
        .route("/mcp", post(agents::serve)).route("/launch", post(launch)).merge(office::routes()).merge(scores::routes()).layer(middleware::from_fn(guard)).with_state(e.clone());
    let url = way_in(&e);
    if quiet { println!("Willcall is open on port {}.", place::port()) } else { show(&url); eprintln!("Willcall is open. To close it, press Quit Willcall on the page, or Ctrl+C here.") }
    let w = e.clone();
    let stop = async move { tokio::select! { _ = ended() => {}, _ = w.bye.notified() => tokio::time::sleep(std::time::Duration::from_millis(400)).await } };
    tokio::select! { r = axum::serve(l, app) => if let Err(x) = r { eprintln!("Willcall stopped: {x}") }, _ = stop => {} }
}
