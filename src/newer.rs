//! “Look for a new version” is a button, and pressing it is the only time Willcall asks anyone about itself. It never looks by itself, and never downloads or changes anything.
use crate::{market::lock, office::{App, Out, Press, no}, pages::{copy, shell, stranger}, place};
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
enum Get { Line(&'static str, &'static str), Folder(&'static str), Bundle, Page }
const SH: &str = "curl -fsSL https://raw.githubusercontent.com/af0nx/willcall-app/main/install.sh | sh";
const PS: &str = "irm https://raw.githubusercontent.com/af0nx/willcall-app/main/install.ps1 | iex";
/// Every way to install has its own way to get the next one, and where this program is says which it was.
fn way(exe: &str) -> Get {
    let (p, term) = (exe.replace('\\', "/"), "a terminal");
    let has = |x: &str| p.contains(x);
    if has("/Cellar/willcall/") { Get::Line("brew upgrade willcall", term) }
    else if has("/scoop/apps/willcall/") { Get::Line("scoop update willcall", "PowerShell") }
    else if has("/WinGet/Packages/") { Get::Line("winget upgrade af0nx.Willcall", "PowerShell") }
    else if p == "/usr/bin/willcall" { Get::Line("yay -S willcall-bin", "a terminal, or use the helper you like") }
    else if has("/Claude Extensions/") { Get::Bundle }
    else if has("/plugins/mcpb/") { Get::Line("claude plugin update willcall@willcall", term) }
    else if has("/.local/lib/willcall/") || has("/Applications/Willcall.app/") { Get::Line(SH, term) }
    else if has("/Programs/Willcall/") { Get::Line(PS, "PowerShell") }
    else if has("/target/release/") { Get::Folder("git pull && cargo build --release") }
    else { Get::Page }
}

fn quit() -> Html { html! { li { "Press " b { "Quit Willcall" } ", at the bottom of this page." } } }
async fn look(State(_): State<App>, _: Press) -> Out {
    let list = place::releases();
    let lost = || no("We couldn’t reach GitHub to look. Try again in a moment. Everything else keeps working.");
    let http = reqwest::Client::builder().user_agent(place::AGENT).timeout(Duration::from_secs(10)).redirect(reqwest::redirect::Policy::none()).build().map_err(|_| lost())?;
    let r = http.get(format!("{list}/latest")).send().await.map_err(|_| lost())?;
    if r.status().is_server_error() || r.status() == StatusCode::TOO_MANY_REQUESTS { return Err(lost()) }
    let to = r.headers().get(header::LOCATION).and_then(|x| x.to_str().ok()).unwrap_or("");
    *lock(&SAID) = Some(newest(&list, to).ok_or_else(|| no("GitHub’s answer made no sense to us, so we can’t say. Look for yourself at github.com/af0nx/willcall-app/releases."))?);
    Ok(Json(json!({ "go": "/version" })).into_response())
}
async fn page(State(e): State<App>, h: HeaderMap) -> Response {
    if !e.known(&h) { return stranger() }
    let (have, said, list) = (mine(), *lock(&SAID), place::releases());
    let exe = std::env::current_exe().map(|p| p.canonicalize().unwrap_or(p).to_string_lossy().to_string()).unwrap_or_default();
    let again = |what: &str| html! { div { button.btn type="button" data-do="/api/version" { (what) } } };
    shell("Version", "", 0, html! { div.stack { @match said {
        None => { h1 { "Version " (text(have)) } p { "Willcall never looks for a new version by itself. Press the button and it asks GitHub, once." } (again("Look for a new version")) }
        Some(None) => { h1 { "Nothing to get yet" } p { "You have " (text(have)) ", and GitHub has no version to download." } (again("Look again")) }
        Some(Some(v)) if v == have => { h1 { "You have the newest version" } p { "It’s " (text(have)) "." } (again("Look again")) }
        Some(Some(v)) if v < have => { h1 { "Yours is newer" } p { "You have " (text(have)) ". The newest one to download is " (text(v)) "." } (again("Look again")) }
        Some(Some(v)) => {
            div { h1 { "Version " (text(v)) " is out" } p { "You have " (text(have)) ". Your bets, agents and results stay: they’re in a folder of their own. " a href=(format!("{list}/tag/v{}", text(v))) target="_blank" rel="noopener noreferrer" { "What’s new" } "." } }
            // Quit takes this page away, so whatever they need from it comes first.
            ol.steps {
                @match way(&exe) {
                    Get::Line(l, at) => { li { div.stack.tight { p { "Copy this line." } (copy(l, "the line")) } } (quit()) li { "Paste it in " (at) ", and open Willcall again." } },
                    Get::Folder(l) => { li { div.stack.tight { p { "Copy this line." } (copy(l, "the line")) } } (quit()) li { "Paste it in the folder with the code, and open Willcall again." } },
                    Get::Bundle => { li { a href=(format!("{list}/latest/download/willcall.mcpb")) target="_blank" rel="noopener noreferrer" { "Download willcall.mcpb" } "." } (quit()) li { "Open the file, and let Claude replace the old one." } },
                    Get::Page => { li { a href=(format!("{list}/latest")) target="_blank" rel="noopener noreferrer" { "Download it" } "." } (quit()) li { "Put it where the old one is, and open it." } },
                }
            }
            p.sm.mut { "We asked GitHub because you pressed. Willcall never looks by itself." }
        }
    } } })
}
pub fn routes() -> Router<App> { Router::new().route("/version", get(page)).route("/api/version", post(look)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_answer_from_github_counts() {
        let l = "https://github.com/af0nx/willcall-app/releases";
        assert_eq!(newest(l, &format!("{l}/tag/v0.3.0")), Some(Some((0, 3, 0))));
        assert_eq!(newest(l, l), Some(None));
        for bad in ["", "/tag/v9.9.9", "https://evil.example/releases/tag/v9.9.9", "https://github.com/af0nx/willcall-app/releases.evil/tag/v9.9.9", "https://github.com/af0nx/willcall-app/releases/tag/v9.9.9/../x", "https://github.com/af0nx/willcall-app/releases/tag/v9.9", "https://github.com/af0nx/willcall-app/releases/tag/v+1.0.0", "https://github.com/af0nx/willcall-app/releases/tag/v1.0.0<script>", "https://github.com/af0nx/willcall-app/releases/tag/v1.0.999999999", "https://github.com/af0nx/willcall-app/releases/tag/v1..0", "https://github.com/af0nx/willcall-app/releases/tag/v١.٠.٠"] { assert_eq!(newest(l, bad), None, "{bad}") }
        assert!(version("0.10.0") > version("0.9.9") && version(env!("CARGO_PKG_VERSION")).is_some());
    }
    #[test]
    fn each_way_to_install_has_its_own_way_to_update() {
        let line = |p: &str| match way(p) { Get::Line(l, _) => l, x => panic!("{p}: {x:?}") };
        assert_eq!(line("/opt/homebrew/Cellar/willcall/0.2.1/bin/willcall"), "brew upgrade willcall");
        assert_eq!(line("C:\\Users\\a\\scoop\\apps\\willcall\\current\\willcall.exe"), "scoop update willcall");
        assert_eq!(line("C:\\Users\\a\\AppData\\Local\\Microsoft\\WinGet\\Packages\\af0nx.Willcall_x\\willcall.exe"), "winget upgrade af0nx.Willcall");
        assert_eq!(line("/usr/bin/willcall"), "yay -S willcall-bin");
        assert_eq!(line("/home/a/.claude/plugins/mcpb/f6e7/server/linux/willcall"), "claude plugin update willcall@willcall");
        assert_eq!((line("/home/a/.local/lib/willcall/willcall"), line("/Applications/Willcall.app/Contents/MacOS/willcall"), line("C:\\Users\\a\\AppData\\Local\\Programs\\Willcall\\willcall.exe")), (SH, SH, PS));
        assert_eq!(way("/home/a/.config/Claude/Claude Extensions/local.mcpb.willcall/server/linux/willcall"), Get::Bundle);
        assert_eq!((way("/home/a/src/willcall/target/release/willcall"), way("/home/a/Downloads/willcall")), (Get::Folder("git pull && cargo build --release"), Get::Page));
    }
}
