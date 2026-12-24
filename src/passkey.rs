//! Passkeys: your face, finger or screen lock says yes to one exact thing, and that yes works once.
//! Everything that can cost money needs one, so a program or an agent that can press buttons still can't bet for you.
use crate::{market::lock, place, time};
use aws_lc_rs::{digest, signature::{ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey}};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::{LazyLock, Mutex}};

/// What checks a passkey. The device keeps the secret.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Passkey { pub id: String, pub alg: i32, pub key: String, pub made: i64, /* times used, on devices that count */ #[serde(default)] pub count: u32 }
/// Every P-256 public key starts like this. The point comes after it.
const P256: [u8; 26] = [0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00];
/// Questions waiting for an answer: what for, and until when.
static ASKED: LazyLock<Mutex<HashMap<String, (String, i64)>>> = LazyLock::new(Default::default);

pub fn secret() -> String { let mut b = [0u8; 32]; getrandom::fill(&mut b).expect("the system has no random numbers"); b.iter().map(|x| format!("{x:02x}")).collect() }
fn sha(b: &[u8]) -> Vec<u8> { digest::digest(&digest::SHA256, b).as_ref().to_vec() }
pub fn mark(secret: &str) -> String { B64.encode(sha(secret.as_bytes())) }
fn ask(what: &str) -> String {
    let (now, c) = (time::now(), B64.encode(secret()));
    let mut a = lock(&ASKED);
    a.retain(|_, x| x.1 > now);
    if a.len() > 200 { a.clear() }
    a.insert(c.clone(), (what.into(), now + 300_000));
    c
}
/// Was this asked for exactly this? Either way it can't be answered again.
fn asked(c: &str, what: &str) -> bool { lock(&ASKED).remove(c).is_some_and(|x| x.1 > time::now() && x.0 == what) }

/// The question inside what the browser wrote, if it was written on our page for this purpose.
fn said(client: &[u8], kind: &str) -> Option<String> {
    let v: Value = serde_json::from_slice(client).ok()?;
    if v["type"] != kind || v["origin"] != place::site() || v["crossOrigin"] == true { return None }
    v["challenge"].as_str().map(Into::into)
}
/// What the device wrote: made for our page, with someone there who unlocked it. Gives the times used and what follows.
fn seen(auth: &[u8]) -> Option<(u32, &[u8])> {
    let (head, rest) = auth.split_at_checked(37)?;
    (head[..32] == sha(b"localhost")[..] && head[32] & 0b101 == 0b101).then(|| (u32::from_be_bytes([head[33], head[34], head[35], head[36]]), rest))
}
/// The new passkey's name, after 16 bytes that say what kind of device made it.
fn named(auth: &[u8], rest: &[u8]) -> Option<Vec<u8>> {
    if auth[32] & 0x40 == 0 || rest.len() < 18 { return None }
    rest.get(18..18 + u16::from_be_bytes([rest[16], rest[17]]) as usize).filter(|n| (16..=1023).contains(&n.len())).map(Into::into)
}
fn signed(alg: i32, key: &[u8], what: &[u8], sig: &[u8]) -> bool {
    match alg {
        -7 => key.strip_prefix(&P256).is_some_and(|p| p.len() == 65 && UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, p).verify(what, sig).is_ok()),
        -257 => UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key).verify(what, sig).is_ok(),
        _ => false,
    }
}
fn raw(s: &str) -> Option<Vec<u8>> { B64.decode(s.trim_end_matches('=')).ok() }

/// What the page needs to make a new one.
pub fn new(have: &[Passkey]) -> Value { json!({ "challenge": ask("new"), "rp": { "id": "localhost", "name": place::NAME }, "user": { "id": B64.encode(&sha(secret().as_bytes())[..16]), "name": place::NAME, "displayName": "Willcall on this computer" }, "have": have.iter().map(|p| &p.id).collect::<Vec<_>>() }) }
#[derive(Deserialize)]
pub struct Made { id: String, client: String, auth: String, alg: i32, key: String }
pub fn add(b: &Made) -> Option<Passkey> {
    let (id, client, auth, key) = (raw(&b.id)?, raw(&b.client)?, raw(&b.auth)?, raw(&b.key)?);
    if !asked(&said(&client, "webauthn.create")?, "new") { return None }
    let (count, rest) = seen(&auth)?;
    if named(&auth, rest)? != id || !matches!(b.alg, -7 | -257) || (b.alg == -7 && !(key.len() == 91 && key.starts_with(&P256))) || key.len() > 1200 { return None }
    Some(Passkey { id: B64.encode(id), alg: b.alg, key: B64.encode(&key), made: time::now(), count })
}
/// What the page needs to ask for a yes to `what`.
pub fn prove(have: &[Passkey], what: &str) -> Value { json!({ "challenge": ask(what), "rp": "localhost", "have": have.iter().map(|p| &p.id).collect::<Vec<_>>() }) }
#[derive(Deserialize)]
pub struct Used { id: String, client: String, auth: String, sig: String }
/// Did one of these passkeys say yes to exactly this, just now? The answer comes in a header, in base64.
pub fn proved(have: &mut [Passkey], what: &str, header: &str) -> bool {
    (|| {
        let b: Used = serde_json::from_slice(&raw(header)?).ok()?;
        let (name, client, auth, sig) = (B64.encode(raw(&b.id)?), raw(&b.client)?, raw(&b.auth)?, raw(&b.sig)?);
        let right = asked(&said(&client, "webauthn.get")?, what);
        let p = have.iter_mut().find(|p| p.id == name)?;
        let (count, _) = seen(&auth)?;
        if !right || !signed(p.alg, &raw(&p.key)?, &[&auth[..], &sha(&client)].concat(), &sig) { return None }
        // Devices that count must count up. One that goes back is a copy.
        if (count > 0 || p.count > 0) && count <= p.count { return None }
        p.count = count;
        Some(())
    })().is_some()
}

#[cfg(all(test, not(feature = "rehearsal")))]
mod tests {
    use super::*;
    use aws_lc_rs::{rand::SystemRandom, signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair}};
    fn auth(site: &str, flags: u8, count: u32, more: &[u8]) -> Vec<u8> { [&sha(site.as_bytes())[..], &[flags], &count.to_be_bytes(), more].concat() }
    fn client(kind: &str, c: &str, origin: &str) -> Vec<u8> { serde_json::to_vec(&json!({ "type": kind, "challenge": c, "origin": origin, "crossOrigin": false })).unwrap() }
    struct Phone { pair: EcdsaKeyPair, id: [u8; 20] }
    impl Phone {
        fn new(n: u8) -> Phone { let d = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new()).unwrap(); Phone { pair: EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, d.as_ref()).unwrap(), id: [n; 20] } }
        fn made(&self, q: &Value, origin: &str) -> Option<Passkey> {
            let key = [&P256[..], self.pair.public_key().as_ref()].concat();
            add(&Made { id: B64.encode(self.id), client: B64.encode(client("webauthn.create", q["challenge"].as_str().unwrap(), origin)), auth: B64.encode(auth("localhost", 0b100_0101, 0, &[&[0u8; 16][..], &20u16.to_be_bytes(), &self.id].concat())), alg: -7, key: B64.encode(key) })
        }
        fn yes(&self, q: &Value, origin: &str, rp: &str, flags: u8, count: u32) -> String {
            let (a, c) = (auth(rp, flags, count, b""), client("webauthn.get", q["challenge"].as_str().unwrap(), origin));
            let sig = self.pair.sign(&SystemRandom::new(), &[&a[..], &sha(&c)].concat()).unwrap();
            B64.encode(serde_json::to_vec(&json!({ "id": B64.encode(self.id), "client": B64.encode(&c), "auth": B64.encode(&a), "sig": B64.encode(sig.as_ref()) })).unwrap())
        }
    }
    #[test]
    fn a_yes_is_for_one_thing_and_works_once() {
        let (me, other, here) = (Phone::new(1), Phone::new(2), place::site());
        assert!(me.made(&new(&[]), "https://evil.example").is_none() && me.made(&json!({ "challenge": "made up" }), &here).is_none());
        let mut l = vec![me.made(&new(&[]), &here).unwrap()];
        let q = prove(&l, "yes:abc");
        let y = me.yes(&q, &here, "localhost", 0b101, 0);
        assert!(proved(&mut l, "yes:abc", &y) && !proved(&mut l, "yes:abc", &y), "it can't be used twice");
        // For another order, from another page, for another site, without unlocking, or by someone else.
        let mut no = |what: &str, f: &dyn Fn(&Value) -> String| { let q = prove(&l, "yes:abc"); let y = f(&q); assert!(!proved(&mut l, what, &y)) };
        no("yes:xyz", &|q| me.yes(q, &here, "localhost", 0b101, 0));
        no("yes:abc", &|q| me.yes(q, "http://localhost:1", "localhost", 0b101, 0));
        no("yes:abc", &|q| me.yes(q, &here, "evil.example", 0b101, 0));
        no("yes:abc", &|q| me.yes(q, &here, "localhost", 0b001, 0));
        no("yes:abc", &|q| other.yes(q, &here, "localhost", 0b101, 0));
        no("yes:abc", &|_| "rubbish".into());
        // A device that counts, going back, is a copy.
        let mut on = |n| { let q = prove(&l, "on"); let y = me.yes(&q, &here, "localhost", 0b101, n); proved(&mut l, "on", &y) };
        assert!(on(5) && on(6) && !on(6) && !on(0));
    }
}
