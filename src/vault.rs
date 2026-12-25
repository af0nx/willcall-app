//! Where the Polymarket key lives, and those of the AI services in a league: the password store this computer already has. Keychain on a Mac, Credential Manager on Windows,
//! and the desktop's own keyring on Linux. It's never in a file of ours, on a page, in a log or in an answer to an agent.
use std::fmt;
use zeroize::Zeroizing;

/// A secret in memory. It's wiped when dropped, and printing it shows nothing.
#[derive(Clone)]
pub struct Secret(Zeroizing<String>);
impl Secret { pub fn new(s: String) -> Self { Secret(Zeroizing::new(s)) } pub fn show(&self) -> &str { &self.0 } }
impl fmt::Debug for Secret { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("(secret)") } }
impl<'de> serde::Deserialize<'de> for Secret { fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> { String::deserialize(d).map(Secret::new) } }

/// The password stores answer slowly, may ask the person something, and can't be asked from inside async code. So each question gets a thread.
async fn apart<T: std::marker::Send + 'static>(f: impl FnOnce() -> Result<T, String> + std::marker::Send + 'static) -> Result<T, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || { let _ = tx.send(f()); });
    rx.await.unwrap_or(Err("the password store broke".into()))
}
pub async fn put(name: &str, s: Secret) -> Result<(), String> { let n = name.to_string(); apart(move || store::put(&n, &s)).await }
/// Ok(None): it isn't there. Err: we couldn't ask, for example because the store is locked.
pub async fn get(name: &str) -> Result<Option<Secret>, String> { let n = name.to_string(); apart(move || store::get(&n)).await }
pub async fn drop(name: &str) -> Result<(), String> { let n = name.to_string(); apart(move || store::drop(&n)).await }

#[cfg(not(feature = "rehearsal"))]
mod store {
    use super::Secret;
    use keyring::{Entry, Error};
    fn at(name: &str) -> Result<Entry, String> { Entry::new("Willcall", name).map_err(|e| e.to_string()) }
    pub fn put(name: &str, s: &Secret) -> Result<(), String> { at(name)?.set_password(s.show()).map_err(|e| e.to_string()) }
    pub fn get(name: &str) -> Result<Option<Secret>, String> { match at(name)?.get_password() { Ok(s) => Ok(Some(Secret::new(s))), Err(Error::NoEntry) => Ok(None), Err(e) => Err(e.to_string()) } }
    pub fn drop(name: &str) -> Result<(), String> { match at(name)?.delete_credential() { Ok(()) | Err(Error::NoEntry) => Ok(()), Err(e) => Err(e.to_string()) } }
}
/// Rehearsals use made-up keys, so a file will do. This isn't in the app people get.
#[cfg(feature = "rehearsal")]
mod store {
    use super::Secret;
    fn at(name: &str) -> std::path::PathBuf { crate::place::folder().join(format!("pretend-vault-{name}")) }
    fn shut() -> Result<(), String> { if crate::place::folder().join("vault-is-locked").exists() { Err("locked".into()) } else { Ok(()) } }
    pub fn put(name: &str, s: &Secret) -> Result<(), String> { shut()?; std::fs::write(at(name), s.show()).map_err(|e| e.to_string()) }
    pub fn get(name: &str) -> Result<Option<Secret>, String> { shut()?; Ok(std::fs::read_to_string(at(name)).ok().map(Secret::new)) }
    pub fn drop(name: &str) -> Result<(), String> { shut()?; let _ = std::fs::remove_file(at(name)); Ok(()) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn secrets_never_print() { assert_eq!(format!("{:?}", super::Secret::new("abc".into())), "(secret)") }
    /// Uses this computer's real password store, under a name of its own, so it only runs when asked: cargo test -- --ignored
    #[cfg(not(feature = "rehearsal"))]
    #[tokio::test]
    #[ignore = "uses the real password store"]
    async fn the_real_password_store() {
        let (n, s) = ("self-test", "x".repeat(88));
        super::put(n, super::Secret::new(s.clone())).await.unwrap();
        assert_eq!(super::get(n).await.unwrap().map(|x| x.show().to_string()), Some(s));
        super::drop(n).await.unwrap();
        assert!(super::get(n).await.unwrap().is_none() && super::drop(n).await.is_ok());
    }
}
