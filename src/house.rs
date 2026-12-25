//! Who holds the account: Polymarket US, with the customer's key, or the practice account on this computer.
//! It's decided when the app opens and never changes while it runs, so a practice order can't end up at the exchange.
use crate::{exchange::*, polymarket::{self, Us}, practice::Practice};

pub enum House { Real(Us), Practice(Practice) }
impl House {
    /// On the market's own steps, which are the same for both.
    pub async fn fit(&self, s: &Send) -> Said<Send> { polymarket::on_steps(s).await }
    /// `rate`: the fee of this market.
    pub async fn place(&self, s: &Send, rate: f64) -> Said<Seen> { match self { House::Real(u) => u.place(s).await, House::Practice(p) => p.place(s, rate).await } }
    pub async fn look(&self, id: &str, s: &Send) -> Said<Seen> { match self { House::Real(u) => u.look(id, s).await, House::Practice(p) => p.look(id, s).await } }
    pub async fn find(&self, s: &Send, since: i64) -> Said<Option<Seen>> { match self { House::Real(u) => u.find(s, since).await, House::Practice(p) => Ok(p.find(s)) } }
    pub async fn cancel(&self, id: &str, slug: &str) -> Said<()> { match self { House::Real(u) => u.cancel(id, slug).await, House::Practice(p) => p.cancel(id) } }
    /// Shares before this order in the line, now and at first. Only the practice account knows its place.
    pub fn ahead(&self, id: &str) -> Option<(f64, f64)> { match self { House::Real(_) => None, House::Practice(p) => p.ahead(id) } }
    /// Practice trades are never lost or canceled afterwards, so there's nothing to look up.
    pub async fn trades(&self, slug: &str, since: i64) -> Said<Vec<Trade>> { match self { House::Real(u) => u.trades(slug, since).await, House::Practice(_) => Ok(vec![]) } }
    pub async fn whole(&self) -> Said<Whole> { match self { House::Real(u) => u.whole().await, House::Practice(p) => p.whole().await } }
}
