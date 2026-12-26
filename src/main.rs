//! Willcall for your own computer. It opens in a window of its own or in your browser, keeps your Polymarket US key in this computer's password store,
//! and sends the orders you confirm. There's a practice account with made-up money, and `willcall mcp` connects your agents.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod agents;
mod alerts;
mod brains;
mod bring;
mod brought;
mod cards;
mod door;
mod exchange;
mod faces;
mod hand;
mod honest;
mod house;
mod how;
mod lab;
mod league;
mod makers;
mod market;
mod morning;
mod newer;
mod notebook;
mod office;
mod orders;
mod own;
mod pages;
mod passkey;
mod place;
mod players;
mod polymarket;
mod practice;
mod results;
mod same;
mod scores;
mod season;
mod start;
mod states;
mod table;
mod time;
mod tonight;
mod vault;
mod wake;
mod week;
mod welcome;
mod window;
// Only the real password store needs it.
#[cfg(feature = "rehearsal")]
use keyring as _;
use axum::{Router, extract::Request, http::{HeaderName, HeaderValue, StatusCode, header}, middleware::{self, Next}, response::{IntoResponse, Response}, routing::{get, post}};
use office::Office;

/// What our page may load and run: only what comes with the app, and team logos are left out.
const RULES: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
/// A page on the internet can make a browser call this computer by another name. So only our own names get an answer.
async fn guard(r: Request, next: Next) -> Response {
    let host = r.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    let port = place::port();
    if host != format!("localhost:{port}") && host != format!("127.0.0.1:{port}") { return (StatusCode::MISDIRECTED_REQUEST, "Not here.").into_response() }
    let mut r = next.run(r).await;
    for (k, v) in [(header::CONTENT_SECURITY_POLICY, RULES), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::REFERRER_POLICY, "no-referrer"), (header::CACHE_CONTROL, "no-store"), /* no other page can load any of it, not even to see if we're here */ (HeaderName::from_static("cross-origin-resource-policy"), "same-origin")] { r.headers_mut().insert(k, HeaderValue::from_static(v)); }
    r
}
/// Someone else is at our address.
fn taken(quiet: bool) -> ! {
    window::trouble("Willcall can’t open", &format!("Another program on this computer is using port {}, the one Willcall needs.\nIf someone else is logged in here with Willcall open, ask them to quit it. If not, restart the computer and open Willcall before anything else.", place::port()), quiet);
    std::process::exit(1)
}
async fn ended() {
    #[cfg(unix)]
    { let mut t = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals"); tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = t.recv() => {} } }
    #[cfg(not(unix))]
    { let _ = tokio::signal::ctrl_c().await; }
}

#[tokio::main]
async fn main() {
    wake::me();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |x: &str| args.iter().any(|a| a == x);
    if has("mcp") { return agents::stdio(args.iter().position(|a| a == "--as").map(|i| args.get(i + 1).cloned().unwrap_or_default()), has("--start")).await }
    if args.first().is_some_and(|a| a == "try-maker") { window::terminal(); std::process::exit(lab::run(&args[1..]).await) }
    let league = args.first().is_some_and(|a| a == "league");
    if league && args.get(1).is_some_and(|a| a == "check") { window::terminal(); std::process::exit(!table::check(args.get(2)) as i32) }
    if has("--version") { window::terminal(); return println!("willcall {}", env!("CARGO_PKG_VERSION")) }
    if args.iter().any(|a| !["--quiet", "--practice", "--browser", "league"].contains(&a.as_str())) { window::terminal(); return println!("willcall             open the app\nwillcall --practice  open it with made-up money{}\nwillcall --browser   open it in a tab of your browser\nwillcall --quiet     start it without opening anything\nwillcall mcp         connect an agent, over stdin and stdout\n             --as name: the one with an account of its own by that name\n             --start: open Willcall when the agent needs it and it’s closed\nwillcall try-maker   try a maker on made-up games\nwillcall league      open it on the AI league\n             check FILE: go over a season someone sent you", if place::OPEN { "" } else { ", which is all this version has" }) }
    let (quiet, show) = (has("--quiet"), |url: &str| window::show(&if league { format!("{url}&to=league") } else { url.into() }, has("--browser")));
    // Our address is also what keeps two copies from working on one account.
    let l = match tokio::net::TcpListener::bind(("127.0.0.1", place::port())).await {
        Ok(l) => l,
        Err(_) => match door::already().await { Some(url) => { if !quiet { show(&url) } return } None => taken(quiet) },
    };
    // Browsers know localhost by two addresses. Whoever has the other one would get what's meant for us, so it's ours too, or nobody's.
    let six = match tokio::net::TcpListener::bind(("::1", place::port())).await { Ok(l) => Some(l), Err(x) if [std::io::ErrorKind::AddrInUse, std::io::ErrorKind::PermissionDenied].contains(&x.kind()) => taken(quiet), Err(_) => None };
    let e = match Office::open() { Ok(e) => e, Err(x) => { window::trouble("Willcall can’t open", &format!("It couldn’t use its own files, and left them as they are.\n{x}\nIf that says permission or access denied, make sure you can write in that folder. If the disk is full, make some room. If the file is broken, move it somewhere else and open Willcall again: that part starts over."), quiet); std::process::exit(1) } };
    e.start();
    if place::practice() { notebook::start(&e); alerts::start(&e); season::start(&e) }
    let app = Router::new().route("/", get(pages::home)).route("/open", get(pages::open)).route("/markets", get(pages::markets)).route("/market/{cat}/{event}/{slug}", get(pages::market)).route("/confirm/{token}", get(pages::confirm)).route("/agents", get(pages::connect)).route("/makers", get(pages::makers)).route("/how", get(how::page)).route("/week", get(week::page)).route("/ui/{file}", get(pages::file))
        .route("/mcp", post(agents::serve)).route("/launch", get(door::here).post(door::launch)).merge(office::routes()).merge(scores::routes()).merge(newer::routes()).layer(middleware::from_fn(guard)).with_state(e.clone());
    let url = door::way_in(&e);
    if quiet { println!("Willcall is open on port {}.", place::port()) } else { show(&url); eprintln!("Willcall is open. To close it, press Quit Willcall on the page, or Ctrl+C here.") }
    let w = e.clone();
    let stop = async move { tokio::select! { _ = ended() => {}, _ = w.bye.notified() => tokio::time::sleep(std::time::Duration::from_millis(400)).await } };
    let other = { let app = app.clone(); async move { match six { Some(l) => axum::serve(l, app).await, None => std::future::pending().await } } };
    tokio::select! { r = async { tokio::select! { r = axum::serve(l, app) => r, r = other => r } } => if let Err(x) = r { eprintln!("Willcall stopped: {x}") }, _ = stop => {} }
}
