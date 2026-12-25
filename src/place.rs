//! Which exchange this copy talks to, and where it keeps its things. Decided when it's built, so nothing running next to it can point it somewhere else.
use std::path::PathBuf;

/// Can people connect a key and bet with real money? It stays closed until Polymarket US agrees in writing, someone from outside has checked this code, and it reads the exchange's live stream: the public book is a copy up to 30 seconds old, and our own order may not be in it yet.
/// Tests with a made-up exchange (`--features rehearsal`) are always open.
pub const OPEN: bool = cfg!(feature = "rehearsal");
/// Made-up money and real prices. It's all there is until real money opens, and after that it's a choice: `willcall --practice`.
pub fn practice() -> bool { !OPEN || std::env::args().skip(1).any(|a| a == "--practice") }
pub const NAME: &str = "Willcall";
pub const AGENT: &str = concat!("willcall/", env!("CARGO_PKG_VERSION"));
/// Our page's address, also written inside every passkey. It has to be localhost: browsers only allow passkeys there or on https.
#[cfg(not(feature = "rehearsal"))]
pub const PORT: u16 = 8947;

#[cfg(not(feature = "rehearsal"))]
mod here {
    pub fn trade() -> String { "https://api.polymarket.us".into() }
    pub fn public() -> String { "https://gateway.polymarket.us".into() }
    pub fn releases() -> String { concat!(env!("CARGO_PKG_REPOSITORY"), "/releases").into() }
    pub fn pace() -> f64 { 1.0 }
    pub fn port() -> u16 { super::PORT }
}
/// A rehearsal only ever talks to this computer.
#[cfg(feature = "rehearsal")]
mod here {
    fn var(k: &str) -> String { std::env::var(k).unwrap_or_else(|_| panic!("a rehearsal needs {k}")) }
    fn local(k: &str) -> String { let v = var(k); assert!(v.starts_with("http://127.0.0.1:"), "{k} has to be on this computer"); v }
    pub fn trade() -> String { local("EXCHANGE") }
    pub fn public() -> String { local("EXCHANGE") }
    pub fn releases() -> String { local("EXCHANGE") + "/releases" }
    pub fn pace() -> f64 { var("PACE").parse().expect("PACE is a number") }
    pub fn port() -> u16 { var("PORT").parse().expect("PORT is a number") }
}
pub use here::*;
pub fn site() -> String { format!("http://localhost:{}", port()) }

/// The folder every system gives an app for its own files.
pub fn folder() -> PathBuf {
    #[cfg(feature = "rehearsal")]
    { return PathBuf::from(std::env::var("FOLDER").expect("a rehearsal needs FOLDER")) }
    #[cfg(not(feature = "rehearsal"))]
    {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = || var("HOME").expect("there’s no home folder");
        if cfg!(windows) { var("LOCALAPPDATA").expect("there’s no LOCALAPPDATA folder").join("Willcall") }
        else if cfg!(target_os = "macos") { home().join("Library/Application Support/Willcall") }
        else { var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")).join("willcall") }
    }
}
