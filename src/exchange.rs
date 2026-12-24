//! The words we use to talk about orders at the exchange. polymarket.rs turns them into requests.
//! Nothing here decides what to bet: it only carries out what the customer asked for, inside the limits they set.
use serde::{Deserialize, Serialize};

/// The fee for buying right away with a key: this much of shares × price × (1 − price). Waiting in line has none.
pub const FEE: f64 = 0.0695;
/// The fee their market list is written in.
pub const LISTED: f64 = 0.11;
/// Seconds after which something we sent, and never got an answer for, can't get in anymore and would show in what they hold.
/// A signature is good for 30, and what they couldn't handle in 5 is dropped. The rest is for their own lists to catch up.
pub const LATE: f64 = 90.0;

/// How long an order lives.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Life {
    /// Take what's for sale up to the price, and drop the rest.
    Now,
    /// Wait in line, never paying a fee, until this moment (milliseconds). Refused if it would trade at once.
    Until(i64),
}

/// One order, in the customer's terms: a side of a market, and the most to pay (or the least to take) for each share of that side.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Send {
    /// Our own name for this order. The same name is only ever used again for the same order, so sending it twice can't buy twice.
    pub key: String,
    pub slug: String, pub long: bool, pub buy: bool, pub shares: f64, pub price: f64, pub life: Life,
    /// Did a person press the button, or did the smart maker or a bot do it? The exchange wants to know.
    pub human: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Where { /* accepted, not in line yet */ Sending, Waiting, Filled, /* taken out, expired, or the rest was dropped */ Over, /* never entered, and why */ Refused(String) }

/// What the exchange says about one order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Seen { pub id: String, pub state: Where, pub filled: f64, /* paid or received for what filled, without the fee */ pub usd: f64, pub fee: f64 }

/// What the customer owns there.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Held { pub slug: String, pub title: String, pub pick: String, pub long: bool, pub shares: f64, pub cost: f64 }

/// The whole account at one moment.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Whole { /* free to bet with */ pub cash: f64, /* promised to orders in line, theirs included */ pub tied: f64, pub held: Vec<Own> }
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Own { #[serde(flatten)] pub of: Held, /* shares no order is already selling */ pub free: f64 }
/// One trade in the exchange's history. It doesn't say which order it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Trade { pub id: String, pub slug: String, /* always of the long side */ pub price: f64, pub shares: f64, pub at: i64, /* took what was for sale, instead of waiting in line */ pub taker: bool, /* canceled by the exchange afterwards */ pub void: bool }

/// What can go wrong. The difference between "it didn't happen" and "we can't tell" decides whether it's safe to send again.
#[derive(Clone, Debug, PartialEq)]
pub enum Oops {
    /// Refused. Nothing happened, and sending the same thing again won't help.
    No(String),
    /// Too busy or closed for a moment. Nothing happened, and it can be sent again.
    Later,
    /// The answer never came. It may have gone through: look before doing anything else.
    Unknown,
    /// The key doesn't work anymore.
    Key,
}
pub type Said<T> = Result<T, Oops>;
