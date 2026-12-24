//! How the app appears: in a window of its own when there's a browser that can make one, and in the customer's browser when there isn't.
use std::{path::PathBuf, process::{Command, Stdio}};

/// Browsers that open a page in a window of its own, the most used first.
#[cfg(target_os = "macos")]
const KNOWN: [&str; 5] = ["Google Chrome", "Microsoft Edge", "Brave Browser", "Vivaldi", "Chromium"];
#[cfg(windows)]
const KNOWN: [&str; 4] = ["Google\\Chrome\\Application\\chrome.exe", "Microsoft\\Edge\\Application\\msedge.exe", "BraveSoftware\\Brave-Browser\\Application\\brave.exe", "Vivaldi\\Application\\vivaldi.exe"];
#[cfg(not(any(target_os = "macos", windows)))]
const KNOWN: [&str; 11] = ["google-chrome-stable", "google-chrome", "com.google.Chrome", "microsoft-edge-stable", "microsoft-edge", "com.microsoft.Edge", "brave-browser", "com.brave.Browser", "vivaldi-stable", "chromium", "chromium-browser"];

/// Where programs are on this system.
fn places() -> Vec<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|x| !x.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") { return [Some(PathBuf::from("/Applications")), var("HOME").map(|h| h.join("Applications"))].into_iter().flatten().collect() }
    if cfg!(windows) { return ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(|k| var(k)).collect() }
    // The last two are where Flatpak puts them.
    var("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default().into_iter().filter(|p| p.is_absolute()).chain([PathBuf::from("/var/lib/flatpak/exports/bin")]).chain(var("HOME").map(|h| h.join(".local/share/flatpak/exports/bin"))).collect()
}
/// The first of them that's installed.
fn find(places: &[PathBuf]) -> Option<PathBuf> {
    KNOWN.iter().flat_map(|k| places.iter().map(move |p| p.join(if cfg!(target_os = "macos") { format!("{k}.app") } else { k.to_string() }))).find(|p| if cfg!(target_os = "macos") { p.is_dir() } else { p.is_file() })
}
fn own(browser: PathBuf, url: &str) -> Command {
    let mut c = if cfg!(target_os = "macos") { let mut c = Command::new("open"); c.arg("-na").arg(browser).arg("--args"); c } else { Command::new(browser) };
    c.arg(format!("--app={url}")).arg("--no-first-run");
    c
}
fn tab(url: &str) -> Command {
    let mut c = if cfg!(windows) { /* by its full name, or Windows would first look for one next to our own file, which can be in Downloads */ let mut c = Command::new(std::env::var_os("SystemRoot").map_or("rundll32".into(), |r| PathBuf::from(r).join("System32\\rundll32.exe"))); c.arg("url.dll,FileProtocolHandler"); c } else { Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }) };
    c.arg(url);
    c
}
fn start(mut c: Command) -> std::io::Result<()> {
    // Closing Willcall with Ctrl-C must not close the browser with it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let mut p = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::spawn(move || p.wait());
    Ok(())
}
/// Open it. `plain`: they asked for their own browser. In a rehearsal it's only printed.
pub fn show(url: &str, plain: bool) {
    println!("{url}");
    if cfg!(feature = "rehearsal") { return }
    if !plain && let Some(b) = find(&places()) && start(own(b, url)).is_ok() { return }
    if let Err(e) = start(tab(url)) { eprintln!("Open that address in your browser. We couldn’t do it for you: {e}") }
}

/// The app can't open. Someone who pressed an icon has no terminal to read this in, so it's a page in their browser too.
/// `quiet`: they asked for nothing to open.
pub fn trouble(title: &str, text: &str, quiet: bool) {
    use std::io::IsTerminal;
    terminal();
    eprintln!("{title}\n{text}");
    if quiet || cfg!(feature = "rehearsal") || (!cfg!(windows) && std::io::stderr().is_terminal()) { return }
    // A new name each time, and never one that's there: others can write in this folder too.
    let p = std::env::temp_dir().join(format!("willcall-could-not-open-{}.html", &crate::passkey::secret()[..12]));
    if std::fs::File::create_new(&p).and_then(|mut f| std::io::Write::write_all(&mut f, page(title, text).as_bytes())).is_ok() { let _ = start(tab(&p.to_string_lossy())); }
}
fn page(title: &str, text: &str) -> String { maud::html! { (maud::DOCTYPE) html lang="en" { head { meta charset="utf-8"; meta name="viewport" content="width=device-width, initial-scale=1"; meta name="color-scheme" content="light dark"; title { (title) } } body style="font: 1.1rem/1.5 system-ui, sans-serif; max-width: 34rem; margin: 12vh auto; padding: 0 1.4rem" { h1 { (title) } @for l in text.lines() { p { (l) } } } } }.into_string() }
/// On Windows an app with a window has no terminal, not even when it's started from one. This borrows the one it was started from, for what's only words.
pub fn terminal() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn AttachConsole(process: u32) -> i32; }
        // u32::MAX: whoever started us. Without one nothing changes, and words that go to a file or another program still do.
        unsafe { AttachConsole(u32::MAX); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_of_trouble_is_only_words() { let p = page("Willcall can’t open", "One.\nIn <b>C:\\x</b>"); assert!(p.contains("<p>One.</p><p>In &lt;b&gt;C:\\x&lt;/b&gt;</p>"), "{p}") }
    #[test]
    fn it_finds_the_browser_people_have() {
        let dir = std::env::temp_dir().join(format!("willcall-window-{}", std::process::id()));
        let (a, b) = (dir.join("a"), dir.join("b"));
        let put = |at: &PathBuf, k: &str| { let p = at.join(if cfg!(target_os = "macos") { format!("{k}.app") } else { k.into() }); if cfg!(target_os = "macos") { std::fs::create_dir_all(&p).unwrap() } else { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, "").unwrap() } p };
        let l = [a.clone(), b.clone()];
        assert_eq!(find(&l), None);
        // The order of the list decides, not the folder it's in.
        let last = put(&a, KNOWN[KNOWN.len() - 1]);
        assert_eq!(find(&l), Some(last));
        let first = put(&b, KNOWN[0]);
        assert_eq!(find(&l), Some(first.clone()));
        let c = own(first, "http://localhost:8947/open?t=1");
        assert!(c.get_args().any(|x| x == "--app=http://localhost:8947/open?t=1"), "{c:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
