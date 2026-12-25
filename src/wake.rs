//! `willcall mcp --start`: an agent’s first question opens Willcall when it’s closed. People who got it inside Claude have no icon to press.
use crate::{door, office::{Local, read}, place};
use std::{path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::LazyLock, time::Duration};

/// Where this program is, asked once, when it starts. An update puts the next one in the same place, and on Linux asking after that gives the one that was deleted.
pub fn me() -> &'static Path { static ME: LazyLock<PathBuf> = LazyLock::new(|| std::env::current_exe().unwrap_or_else(|_| "willcall".into())); &ME }

/// Is it Willcall that answers at our address?
pub async fn open(http: &reqwest::Client) -> bool { match read::<Local>("local.json").ok().flatten() { Some(l) => door::ours(http, &l.launch).await.is_some(), None => false } }
/// Starts this same program without a window and waits for it to answer. From then on it’s on its own: the agent can close, and orders are still watched.
pub async fn up(http: &reqwest::Client) -> bool {
    let Ok(mut p) = start(me()) else { return false };
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if open(http).await { std::thread::spawn(move || p.wait()); return true }
        // It gave up: someone else has our address, or it can’t use its files. When another copy was faster it ends well, and that one answers soon.
        if p.try_wait().is_ok_and(|x| x.is_some_and(|x| !x.success())) { return false }
    }
    false
}
/// Nothing of it may reach the agent: what `willcall mcp` prints is the conversation.
fn start(me: &Path) -> std::io::Result<Child> {
    let mut c = Command::new(me);
    c.arg("--quiet").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if place::OPEN && place::practice() { c.arg("--practice"); }
    // Not in the agent’s folder: Windows doesn’t let anyone move a folder some program is in.
    if let Some(d) = me.parent() { c.current_dir(d); }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c.spawn()
}
