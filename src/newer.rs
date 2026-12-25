//! “Look for a new version” is a button, and pressing it is the only time the app asks anyone about itself. It never looks by itself, and never downloads or changes anything.
use crate::{market::lock, office::{App, Out, Press, no}, pages::{copy, shell, stranger}, place, wake};
use axum::{Json, Router, extract::State, http::{HeaderMap, StatusCode, header}, response::{IntoResponse, Response}, routing::{get, post}};
use maud::{Html, html};
use serde_json::json;
use std::{sync::Mutex, time::Duration};

type Version = (u32, u32, u32);
/// What GitHub said the last time somebody pressed. Inside, None is that nothing is out.
static SAID: Mutex<Option<Option<Version>>> = Mutex::new(None);

/// 0.3.0, and nothing that only looks like it.
fn version(s: &str) -> Option<Version> {
    let l: Vec<u32> = s.split('.').map(|x| if (1..=5).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_digit()) { x.parse().ok() } else { None }).collect::<Option<_>>()?;
    if let [a, b, c] = l[..] { Some((a, b, c)) } else { None }
}
fn text(v: Version) -> String { format!("{}.{}.{}", v.0, v.1, v.2) }
fn mine() -> Version { version(env!("CARGO_PKG_VERSION")).expect("our own version") }
/// GitHub answers with where the newest one is, and the address ends in its number. When nothing is out it’s the list itself.
fn newest(list: &str, to: &str) -> Option<Option<Version>> { if to == list { return Some(None) } version(to.strip_prefix(list)?.strip_prefix("/tag/v")?).map(Some) }

#[derive(Debug, PartialEq)]
enum Get { Line(String, &'static str), Folder(&'static str), Bundle, Page }
/// The name people type. It and the address of the code are written once, in Cargo.toml.
const ID: &str = env!("CARGO_PKG_NAME");
fn repo() -> &'static str { env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/") }
fn sh() -> String { format!("curl -fsSL https://raw.githubusercontent.com/{}/main/install.sh | sh", repo()) }
fn ps() -> String { format!("irm https://raw.githubusercontent.com/{}/main/install.ps1 | iex", repo()) }
/// The one file that Claude Desktop installs.
pub fn bundle() -> Html { html! { a href=(format!("{}/latest/download/{ID}.mcpb", place::releases())) target="_blank" rel="noopener noreferrer" { "Download " (ID) ".mcpb" } } }
/// Every way to install has its own way to get the next one, and where this program is says which it was.
fn way(exe: &str) -> Get {
    let (p, term, name) = (exe.replace('\\', "/"), "a terminal", place::NAME);
    let has = |x: String| p.contains(&x);
    if has(format!("/Cellar/{ID}/")) { Get::Line(format!("brew upgrade {ID}"), term) }
    else if has(format!("/scoop/apps/{ID}/")) { Get::Line(format!("scoop update {ID}"), "PowerShell") }
    else if has("/WinGet/Packages/".into()) { Get::Line(format!("winget upgrade {}.{}", repo().split('/').next().unwrap_or(""), name.replace(' ', "")), "PowerShell") }
    else if p == format!("/usr/bin/{ID}") { Get::Line(format!("yay -S {ID}-bin"), "a terminal, or use the helper you like") }
    else if has("/Claude Extensions/".into()) { Get::Bundle }
    else if has("/plugins/mcpb/".into()) { Get::Line(format!("claude plugin update {ID}@{ID}"), term) }
    else if has(format!("/.local/lib/{ID}/")) || has(format!("/Applications/{name}.app/")) { Get::Line(sh(), term) }
    else if has(format!("/Programs/{name}/")) { Get::Line(ps(), "PowerShell") }
    else if has("/target/release/".into()) { Get::Folder("git pull && cargo build --release") }
    else { Get::Page }
}

fn quit() -> Html { html! { li { "Press " b { "Quit " (place::NAME) } ", at the bottom of this page." } } }
async fn look(State(_): State<App>, _: Press) -> Out {
    let list = place::releases();
    let lost = || no("We couldn’t reach GitHub to look. Try again in a moment. Everything else keeps working.");
    let http = reqwest::Client::builder().user_agent(place::AGENT).timeout(Duration::from_secs(10)).redirect(reqwest::redirect::Policy::none()).build().map_err(|_| lost())?;
    let r = http.get(format!("{list}/latest")).send().await.map_err(|_| lost())?;
    if r.status().is_server_error() || r.status() == StatusCode::TOO_MANY_REQUESTS { return Err(lost()) }
    let to = r.headers().get(header::LOCATION).and_then(|x| x.to_str().ok()).unwrap_or("");
    *lock(&SAID) = Some(newest(&list, to).ok_or_else(|| no(&format!("GitHub’s answer made no sense to us, so we can’t say. Look for yourself at github.com/{}/releases.", repo())))?);
    Ok(Json(json!({ "go": "/version" })).into_response())
}
async fn page(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let (have, said, list) = (mine(), *lock(&SAID), place::releases());
    let exe = wake::me().canonicalize().unwrap_or_else(|_| wake::me().into()).to_string_lossy().to_string();
    let again = |what: &str| html! { div { button.btn type="button" data-do="/api/version" { (what) } } };
    shell("Version", "", 0, html! { div.stack { @match said {
        None => { h1 { "Version " (text(have)) } p { (place::NAME) " never looks for a new version by itself. Press the button and it asks GitHub, once." } (again("Look for a new version")) }
        Some(None) => { h1 { "Nothing to get yet" } p { "You have " (text(have)) ", and GitHub has no version to download." } (again("Look again")) }
        Some(Some(v)) if v == have => { h1 { "You have the newest version" } p { "It’s " (text(have)) "." } (again("Look again")) }
        Some(Some(v)) if v < have => { h1 { "Yours is newer" } p { "You have " (text(have)) ". The newest one to download is " (text(v)) "." } (again("Look again")) }
        Some(Some(v)) => {
            div { h1 { "Version " (text(v)) " is out" } p { "You have " (text(have)) ". Your bets, agents and results stay: they’re in a folder of their own. " a href=(format!("{list}/tag/v{}", text(v))) target="_blank" rel="noopener noreferrer" { "What’s new" } "." } }
            // Quit takes this page away, so whatever they need from it comes first.
            ol.steps {
                @match way(&exe) {
                    Get::Line(l, at) => { li { div.stack.tight { p { "Copy this line." } (copy(&l, "the line")) } } (quit()) li { "Paste it in " (at) ", and open " (place::NAME) " again." } },
                    Get::Folder(l) => { li { div.stack.tight { p { "Copy this line." } (copy(l, "the line")) } } (quit()) li { "Paste it in the folder with the code, and open " (place::NAME) " again." } },
                    Get::Bundle => { li { (bundle()) "." } (quit()) li { "Open the file, and let Claude replace the old one." } },
                    Get::Page => { li { a href=(format!("{list}/latest")) target="_blank" rel="noopener noreferrer" { "Download it" } "." } (quit()) li { "Put it where the old one is, and open it." } },
                }
            }
            p.sm.mut { "We asked GitHub because you pressed. " (place::NAME) " never looks by itself." }
        }
    } } })
}
pub fn routes() -> Router<App> { Router::new().route("/version", get(page)).route("/api/version", post(look)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_answer_from_github_counts() {
        let l = "https://github.com/a/b/releases";
        assert_eq!(newest(l, &format!("{l}/tag/v0.3.0")), Some(Some((0, 3, 0))));
        assert_eq!(newest(l, l), Some(None));
        for bad in ["", "/tag/v9.9.9", "https://evil.example/releases/tag/v9.9.9", "https://github.com/a/b/releases.evil/tag/v9.9.9"] { assert_eq!(newest(l, bad), None, "{bad}") }
        for bad in ["9.9.9/../x", "9.9", "+1.0.0", "1.0.0<script>", "1.0.999999999", "1..0", "١.٠.٠"] { assert_eq!(newest(l, &format!("{l}/tag/v{bad}")), None, "{bad}") }
        assert!(version("0.10.0") > version("0.9.9") && version(env!("CARGO_PKG_VERSION")).is_some());
    }
    #[test]
    fn each_way_to_install_has_its_own_way_to_update() {
        let at = |p: &str| way(&p.replace("ID", ID).replace("NAME", place::NAME));
        let line = |p: &str| match at(p) { Get::Line(l, _) => l.replace(ID, "ID"), x => panic!("{p}: {x:?}") };
        assert_eq!(line("/opt/homebrew/Cellar/ID/0.2.1/bin/ID"), "brew upgrade ID");
        assert_eq!(line("C:\\Users\\a\\scoop\\apps\\ID\\current\\ID.exe"), "scoop update ID");
        assert!(line("C:\\Users\\a\\AppData\\Local\\Microsoft\\WinGet\\Packages\\x.y_z\\ID.exe").starts_with("winget upgrade "));
        assert_eq!(line("/usr/bin/ID"), "yay -S ID-bin");
        assert_eq!(line("/home/a/.claude/plugins/mcpb/f6e7/server/linux/ID"), "claude plugin update ID@ID");
        for p in ["/home/a/.local/lib/ID/ID", "/Applications/NAME.app/Contents/MacOS/ID"] { assert_eq!(at(p), Get::Line(sh(), "a terminal")) }
        assert_eq!(at("C:\\Users\\a\\AppData\\Local\\Programs\\NAME\\ID.exe"), Get::Line(ps(), "PowerShell"));
        assert_eq!(at("/home/a/.config/Claude/Claude Extensions/local.mcpb.ID/server/linux/ID"), Get::Bundle);
        assert_eq!((at("/home/a/src/ID/target/release/ID"), at("/home/a/Downloads/ID")), (Get::Folder("git pull && cargo build --release"), Get::Page));
    }
    #[test]
    fn the_lines_to_paste_are_the_ones_in_the_readme() { let r = include_str!("../README.md"); assert!(r.contains(&sh()) && r.contains(&ps())) }
}
