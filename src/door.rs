//! How this person's own programs find the copy that's running, and know that it's really Willcall. Anyone on this computer can take our address while we're closed,
//! so no secret is ever sent there first. Each side makes up a word, and only someone who can read our folder can sign it.
use crate::{market::lock, office::{App, Local, read}, passkey::secret, place};
use aws_lc_rs::{constant_time::verify_slices_are_equal, hmac};
use axum::{Json, extract::State, http::{HeaderMap, StatusCode, header}, response::{IntoResponse, Response}};
use serde_json::{Value, json};
use std::time::Duration;

/// `what` says what it's for, so a signature for one thing is never good for another.
fn sign(key: &str, what: &str, word: &str) -> String { hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key.as_bytes()), format!("{what}:{word}").as_bytes()).as_ref().iter().map(|x| format!("{x:02x}")).collect() }
fn right(key: &str, what: &str, word: &str, said: &str) -> bool { verify_slices_are_equal(sign(key, what, word).as_bytes(), said.as_bytes()).is_ok() }
fn head<'a>(h: &'a HeaderMap, k: &str) -> &'a str { h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("") }
fn browser(h: &HeaderMap) -> bool { h.contains_key(header::ORIGIN) || h.contains_key("sec-fetch-site") }

/// Signs their word, and gives them one of ours.
pub async fn here(State(e): State<App>, h: HeaderMap) -> Response {
    let word = head(&h, "x-word");
    if browser(&h) || word.is_empty() { return StatusCode::FORBIDDEN.into_response() }
    let mine = lock(&e.word).clone();
    Json(json!({ "sign": sign(&lock(&e.local).launch, "here", word), "word": mine })).into_response()
}
/// A second start of the app asks the first one for a way in. Our word is good for one.
pub async fn launch(State(e): State<App>, h: HeaderMap) -> Response {
    let mut word = lock(&e.word);
    if browser(&h) || !right(&lock(&e.local).launch, "open", &word, head(&h, "x-sign")) { return StatusCode::FORBIDDEN.into_response() }
    *word = secret();
    Json(json!({ "go": way_in(&e) })).into_response()
}
pub fn way_in(e: &App) -> String { format!("{}/open?t={}", place::site(), e.ticket()) }

/// Its word, if it's Willcall that answers at our address.
pub async fn ours(http: &reqwest::Client, launch: &str) -> Option<String> {
    let word = secret();
    let v: Value = http.get(format!("http://127.0.0.1:{}/launch", place::port())).header("x-word", &word).timeout(Duration::from_secs(5)).send().await.ok()?.json().await.ok()?;
    right(launch, "here", &word, v["sign"].as_str()?).then(|| v["word"].as_str().map(Into::into))?
}
/// Is the program at our address another copy of Willcall? Then this is the way into it.
pub async fn already() -> Option<String> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(5)).redirect(reqwest::redirect::Policy::none()).no_proxy().build().ok()?;
    // Two presses on the icon the very first time: the other one is still writing its file, or lets someone else in just now.
    for _ in 0..20 {
        if let Some(l) = read::<Local>("local.json").ok()? {
            let word = ours(&http, &l.launch).await?;
            let r = http.post(format!("http://127.0.0.1:{}/launch", place::port())).header("x-sign", sign(&l.launch, "open", &word)).send().await.ok()?;
            if r.status().is_success() { return r.json::<Value>().await.ok()?["go"].as_str().filter(|u| u.starts_with(&format!("{}/", place::site()))).map(Into::into) }
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_signature_is_for_one_word_and_one_thing() {
        let s = sign("key", "open", "word");
        assert!(right("key", "open", "word", &s) && s.len() == 64);
        assert!(![("other", "open", "word"), ("key", "here", "word"), ("key", "open", "words")].iter().any(|(k, w, x)| right(k, w, x, &s)) && !right("key", "open", "word", ""));
    }
}
