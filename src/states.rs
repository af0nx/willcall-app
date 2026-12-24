//! Where new bets aren't allowed right now. Selling and leaving the line always work, wherever you are.
//! They are part of the code, so changing one takes a new version that everyone can read.

/// `cats`: the categories it covers. Empty: every market.
pub struct Block { pub state: &'static str, pub cats: &'static [&'static str], pub why: &'static str }
pub const SPORTS: [&str; 8] = ["nba", "nhl", "nfl", "cfb", "cbb", "mlb", "tennis", "epl"];
/// Last checked on December 23, 2026.
pub const BLOCKS: [Block; 4] = [
    // A court order from May 29, 2026.
    Block { state: "NV", cats: &[], why: "Polymarket US isn’t available in Nevada right now, because of a court order." },
    // A court order from November 12, 2026: people there can only close what they have.
    Block { state: "LA", cats: &[], why: "Polymarket US doesn’t take new bets from Louisiana right now, because of a court order. You can still sell." },
    // An agreement in court: no new sports contracts from October 26, 2026.
    Block { state: "MI", cats: &SPORTS, why: "Polymarket US doesn’t take new sports bets from Michigan right now. You can still sell." },
    // Reported in the news from December 2, 2026 to January 2, 2027. It stays here until someone checks that it ended.
    Block { state: "UT", cats: &["nba", "nhl", "nfl", "cfb", "cbb", "mlb", "tennis", "epl", "politics", "culture"], why: "Polymarket US doesn’t take new sports, politics or culture bets from Utah right now. You can still sell." },
];
pub const STATES: [(&str, &str); 51] = [("AL", "Alabama"), ("AK", "Alaska"), ("AZ", "Arizona"), ("AR", "Arkansas"), ("CA", "California"), ("CO", "Colorado"), ("CT", "Connecticut"), ("DE", "Delaware"), ("FL", "Florida"), ("GA", "Georgia"), ("HI", "Hawaii"), ("ID", "Idaho"), ("IL", "Illinois"), ("IN", "Indiana"), ("IA", "Iowa"), ("KS", "Kansas"), ("KY", "Kentucky"), ("LA", "Louisiana"), ("ME", "Maine"), ("MD", "Maryland"), ("MA", "Massachusetts"), ("MI", "Michigan"), ("MN", "Minnesota"), ("MS", "Mississippi"), ("MO", "Missouri"), ("MT", "Montana"), ("NE", "Nebraska"), ("NV", "Nevada"), ("NH", "New Hampshire"), ("NJ", "New Jersey"), ("NM", "New Mexico"), ("NY", "New York"), ("NC", "North Carolina"), ("ND", "North Dakota"), ("OH", "Ohio"), ("OK", "Oklahoma"), ("OR", "Oregon"), ("PA", "Pennsylvania"), ("RI", "Rhode Island"), ("SC", "South Carolina"), ("SD", "South Dakota"), ("TN", "Tennessee"), ("TX", "Texas"), ("UT", "Utah"), ("VT", "Vermont"), ("VA", "Virginia"), ("WA", "Washington"), ("WV", "West Virginia"), ("WI", "Wisconsin"), ("WY", "Wyoming"), ("DC", "Washington, D.C.")];
pub fn name(state: &str) -> Option<&'static str> { STATES.iter().find(|s| s.0 == state).map(|s| s.1) }
/// Why a new bet in this category can't be made from there. None: nothing we know stands in the way. The exchange still has the last word.
pub fn refuse(state: &str, cat: &str) -> Option<String> {
    if name(state).is_none() { return Some("First say which state you’re in.".into()) }
    BLOCKS.iter().find(|b| b.state == state && (b.cats.is_empty() || b.cats.contains(&cat))).map(|b| b.why.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::CATS;
    #[test]
    fn who_can_buy_what() {
        let no = |s: &str| CATS.iter().filter(|c| refuse(s, c.id).is_some()).map(|c| c.id).collect::<Vec<_>>();
        assert_eq!((no("NV").len(), no("LA").len(), no("NY").len(), no("MI")), (CATS.len(), CATS.len(), 0, SPORTS.to_vec()));
        assert_eq!(no("UT").len(), 10);
        // Without a state, or with one we don't know, nothing is bought.
        assert!(no("").len() == CATS.len() && no("XX").len() == CATS.len() && no("ny").len() == CATS.len());
    }
    #[test]
    fn every_rule_names_real_places_and_categories() {
        for b in &BLOCKS { assert!(name(b.state).is_some() && b.cats.iter().all(|c| CATS.iter().any(|x| x.id == *c))) }
        assert!(SPORTS.iter().all(|s| CATS.iter().any(|c| c.id == *s && !c.leagues.is_empty())) && CATS.iter().filter(|c| !c.leagues.is_empty()).count() == SPORTS.len());
    }
}
