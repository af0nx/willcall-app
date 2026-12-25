//! Faces for teams, agents and the person, all drawn by us: two colors, a cut of cloth and a few letters. Nobody's logo, and nothing from the internet.
//! A face is a list of shapes, so a page draws it as SVG and a picture draws the very same one on its canvas.
use crate::market::{Team, lock};
use maud::{Html, html};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::{LazyLock, Mutex}};

/// Shapes from back to front, each with its color, in a square of 48. And letters in the middle, if it has any.
#[derive(Clone, Debug, PartialEq)]
pub struct Face { pub shapes: Vec<(String, String)>, pub word: String, pub ink: &'static str }
/// A ticket with its corners punched out. Everything else is drawn inside it.
const CARD: &str = "M6 0H42A6 6 0 0 0 48 6V42A6 6 0 0 0 42 48H6A6 6 0 0 0 0 42V6A6 6 0 0 0 6 0Z";
/// Ways to cut the second color. All of them stay clear of the letters.
const CUTS: [&str; 8] = [
    "M0 37H48V42A6 6 0 0 0 42 48H6A6 6 0 0 0 0 42Z",
    "M6 0H42A6 6 0 0 0 48 6V11H0V6A6 6 0 0 0 6 0Z",
    "M0 7H48V11H0ZM0 37H48V41H0Z",
    "M0 6H4V42H0ZM44 6H48V42H44Z",
    "M48 25V42A6 6 0 0 0 42 48H25Z",
    "M6 0H16L0 16V6A6 6 0 0 0 6 0ZM48 32V42A6 6 0 0 0 42 48H32Z",
    "M0 33L24 42L48 33V39L24 48L0 39Z",
    "M0 15L24 6L48 15V9L24 0L0 9Z",
];
/// Always the same number for the same name, on every computer.
fn seed(s: &str) -> usize { s.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)) as usize >> 7 }

/* ---------- colors ---------- */
fn light(hex: &str) -> f64 {
    let c = |i: usize| { let x = f64::from(u8::from_str_radix(hex.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0)) / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
    0.2126 * c(1) + 0.7152 * c(3) + 0.0722 * c(5)
}
/// How well one color reads on another, from 1 to 21.
fn apart(a: &str, b: &str) -> f64 { let (a, b) = (light(a), light(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
fn ink(on: &str) -> &'static str { if apart(on, "#ffffff") >= 3.0 || apart(on, "#ffffff") >= apart(on, "#1a0b11") { "#ffffff" } else { "#1a0b11" } }
/// The same color with some white or black in it, for teams we only know one color of.
fn shade(hex: &str) -> String {
    let up = light(hex) < 0.25;
    let c = |i: usize| { let x = f64::from(u8::from_str_radix(hex.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0)); (if up { x + (255.0 - x) * 0.55 } else { x * 0.5 }) as u8 };
    format!("#{:02x}{:02x}{:02x}", c(1), c(3), c(5))
}
/// `#1d1160` and nothing else, because it goes into the page.
fn hex(s: &str) -> bool { s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) }

/* ---------- teams ---------- */
/// Their letters and two colors, for the leagues most people bet on. The rest get theirs from the feed, or from their name.
const TEAMS: [(&str, &str); 4] = [
    ("nba", "Hawks ATL c8102e fdb927|Celtics BOS 007a33 ba9653|Nets BKN 111111 ffffff|Hornets CHA 1d1160 00a3b4|Bulls CHI ce1141 111111|Cavaliers CLE 860038 fdbb30|Mavericks DAL 00538c b8c4ca|Nuggets DEN 0e2240 fec524|Pistons DET 1d42ba c8102e|Warriors GSW 1d428a ffc72c|Rockets HOU ce1141 c4ced4|Pacers IND 002d62 fdbb30|Clippers LAC 0c2340 c8102e|Lakers LAL 552583 fdb927|Grizzlies MEM 5d76a9 12173f|Heat MIA 98002e f9a01b|Bucks MIL 00471b eee1c6|Timberwolves MIN 0c2340 78be20|Pelicans NOP 0c2340 b4975a|Knicks NYK 006bb6 f58426|Thunder OKC 007ac1 fdbb30|Magic ORL 0077c0 c4ced4|76ers PHI 006bb6 ed174c|Suns PHX 3b1c70 e56020|Trail Blazers POR e03a3e 111111|Kings SAC 5a2d81 b9c2c7|Spurs SAS 111111 c4ced4|Raptors TOR ce1141 a1a1a4|Jazz UTA 002b5c f9a01b|Wizards WAS 002b5c e31837"),
    ("nfl", "Cardinals ARI 97233f ffb612|Falcons ATL a71930 111111|Ravens BAL 241773 c5a13a|Bills BUF 00338d c60c30|Panthers CAR 0085ca 101820|Bears CHI 0b162a e64100|Bengals CIN fb4f14 111111|Browns CLE 311d00 ff3c00|Cowboys DAL 041e42 a5acaf|Broncos DEN fb4f14 002244|Lions DET 0076b6 b0b7bc|Packers GB 203731 ffb612|Texans HOU 03202f c4122f|Colts IND 002c5f a2aaad|Jaguars JAX 006778 d7a22a|Chiefs KC e31837 ffb81c|Raiders LV 111111 a5acaf|Chargers LAC 0080c6 ffc20e|Rams LA 003594 ffa300|Dolphins MIA 008e97 ffb28a|Vikings MIN 4f2683 ffc62f|Patriots NE 002244 c60c30|Saints NO 101820 d3bc8d|Giants NYG 0b2265 a71930|Jets NYJ 125740 ffffff|Eagles PHI 004c54 a5acaf|Steelers PIT 101820 ffb612|49ers SF aa0000 b3995d|Seahawks SEA 002244 69be28|Buccaneers TB d50a0a 34302b|Titans TEN 0c2340 4b92db|Commanders WAS 5a1414 ffb612"),
    ("nhl", "Ducks ANA cf4520 111111|Bruins BOS 111111 ffb81c|Sabres BUF 003087 ffb81c|Flames CGY d2001c faaf19|Hurricanes CAR ce1126 111111|Blackhawks CHI cf0a2c 111111|Avalanche COL 6f263d 5b8fb9|Blue Jackets CBJ 002654 ce1126|Stars DAL 006847 a7a8aa|Red Wings DET ce1126 ffffff|Oilers EDM 041e42 ff4c00|Panthers FLA 041e42 c8102e|Kings LAK 111111 a2aaad|Wild MIN 154734 c51230|Canadiens MTL af1e2d 192168|Predators NSH ffb81c 041e42|Devils NJD ce1126 111111|Islanders NYI 00539b f47d30|Rangers NYR 0038a8 ce1126|Senators OTT c52032 c2912c|Flyers PHI f74902 111111|Penguins PIT 111111 fcb514|Blues STL 002f87 fcb514|Sharks SJS 006d75 ea7200|Kraken SEA 001628 99d9d9|Lightning TBL 002868 ffffff|Maple Leafs TOR 00205b ffffff|Canucks VAN 00205b 00a651|Mammoth UTA 111111 6cace4|Golden Knights VGK 333f42 b4975a|Capitals WSH 041e42 c8102e|Jets WPG 041e42 ac162c"),
    ("mlb", "Diamondbacks ARI a71930 e3d4ad|Braves ATL ce1141 13274f|Orioles BAL df4601 111111|Red Sox BOS bd3039 0c2340|Cubs CHC 0e3386 cc3433|White Sox CWS 27251f c4ced4|Reds CIN c6011f 111111|Guardians CLE 00385d e50022|Rockies COL 333366 c4ced4|Tigers DET 0c2340 fa4616|Astros HOU 002d62 eb6e1f|Royals KC 004687 bd9b60|Angels LAA ba0021 c4ced4|Dodgers LAD 005a9c ffffff|Marlins MIA 00a3e0 ef3340|Brewers MIL 12284b ffc52f|Twins MIN 002b5c d31145|Mets NYM 002d72 ff5910|Yankees NYY 0c2340 c4ced3|Athletics ATH 003831 efb21e|Phillies PHI e81828 002d72|Pirates PIT 27251f fdb827|Padres SD 2f241d ffc425|Giants SF fd5a1e 27251f|Mariners SEA 0c2c56 00a39b|Cardinals STL c41e3a 0c2340|Rays TB 092c5c 8fbce6|Rangers TEX 003278 c0111f|Blue Jays TOR 134a8e e8291c|Nationals WSH ab0003 14225a"),
];
/// What a team's face needs: its letters and its colors.
type Kit = (String, String, String);
static KNOWN: LazyLock<Mutex<HashMap<String, Kit>>> = LazyLock::new(|| Mutex::new(TEAMS.iter().flat_map(|(c, l)| l.split('|').filter_map(move |t| { let mut p = t.rsplitn(4, ' '); let (b, a, tag, name) = (p.next()?, p.next()?, p.next()?, p.next()?); Some((format!("{c} {name}"), (tag.into(), format!("#{a}"), format!("#{b}")))) })).collect()));
/// Colors for whoever has none of their own.
const SPARE: [(&str, &str); 12] = [("#0f5e59", "#f2b84b"), ("#8a2846", "#f3c9d3"), ("#23407a", "#f28b50"), ("#3f6b2a", "#e8dcae"), ("#6b3fa0", "#7fd1c0"), ("#a3421a", "#ffd9a0"), ("#1c5d8c", "#e8eef2"), ("#74531d", "#f5dfa9"), ("#8c1d1d", "#f0c04c"), ("#2d3e50", "#ff8a7a"), ("#14614a", "#bfe3a8"), ("#5b2a6e", "#ffc94a")];
/// Remember how the feed draws a team. What we know by heart stays as it is.
pub fn learn(cat: &str, t: &Team) {
    let (Some(tag), Some([a, _])) = (&t.tag, &t.color) else { return };
    if t.name.is_empty() || !hex(a) { return }
    let (mut k, key) = (lock(&KNOWN), format!("{cat} {}", t.name));
    if k.len() < 20_000 { k.entry(key).or_insert_with(|| (letters(tag), a.to_lowercase(), shade(a))); }
}
/// Up to four letters or numbers of a name.
fn letters(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).take(4).flat_map(char::to_uppercase).take(4).collect() }
/// Hornets from “Hornets +3.5”.
pub fn bare(pick: &str) -> &str { match pick.rsplit_once(' ') { Some((a, n)) if n.starts_with(['+', '−', '-']) && n.chars().skip(1).all(|c| c.is_ascii_digit() || c == '.') => a, _ => pick } }
/// The face of what was picked: a team, a side of a total, or yes and no.
pub fn pick(cat: &str, pick: &str) -> Face {
    let (name, plain) = (bare(pick), |word: &str| Face { shapes: vec![("#5c1029".into(), CARD.into()), ("#c98a9b".into(), CUTS[2].into())], word: word.into(), ink: "#ffffff" });
    if name.starts_with("Over ") { return plain("OVER") }
    if name.starts_with("Under ") { return plain("UNDR") }
    if name == "Yes" || name == "No" { return plain(&name.to_uppercase()) }
    let n = seed(name);
    let (word, a, b) = lock(&KNOWN).get(&format!("{cat} {name}")).cloned().unwrap_or_else(|| { let (a, b) = SPARE[n % SPARE.len()]; let last = name.rsplit(' ').next().unwrap_or(name); (letters(last).chars().take(3).collect(), a.into(), b.into()) });
    Face { ink: ink(&a), word, shapes: vec![(a, CARD.into()), (b, CUTS[n / 16 % CUTS.len()].into())] }
}

/* ---------- agents, and the person ---------- */
/// How they feel about their bets. Asleep: betting is off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood { Calm, Up, Down, Asleep }
fn looks(m: Mood, ink: &str, y: i32) -> Vec<(String, String)> {
    let eye = |x: i32| match m {
        Mood::Calm => format!("M{} {y}a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0-5.2 0Z", x - 3),
        Mood::Up => format!("M{} {}a4 4.5 0 0 1 8 0h-2.2a1.8 2.2 0 0 0-3.6 0Z", x - 4, y + 2),
        Mood::Down => format!("M{} {}h7a3.5 3.5 0 0 1-7 0Z", x - 4, y - 1),
        Mood::Asleep => format!("M{} {}h7v1.8h-7Z", x - 4, y),
    };
    let mouth = match m { Mood::Calm => format!("M20 {}h8v1.8h-8Z", y + 6), Mood::Up => format!("M18 {}h12a6 5 0 0 1-12 0Z", y + 5), Mood::Down => format!("M19 {}a5 4 0 0 1 10 0h-2a3 2 0 0 0-6 0Z", y + 9), Mood::Asleep => format!("M22 {}a2 2 0 1 0 4 0a2 2 0 1 0-4 0Z", y + 7) };
    vec![(ink.into(), eye(18)), (ink.into(), eye(31)), (ink.into(), mouth)]
}
const HEADS: [&str; 4] = ["M15 14H33A6 6 0 0 1 39 20V33A6 6 0 0 1 33 39H15A6 6 0 0 1 9 33V20A6 6 0 0 1 15 14Z", "M9 16H39A2.5 2.5 0 0 1 41.5 18.5V35.5A2.5 2.5 0 0 1 39 38H9A2.5 2.5 0 0 1 6.5 35.5V18.5A2.5 2.5 0 0 1 9 16Z", "M9 39V27A15 14 0 0 1 39 27V39Z", "M14 14H34L41 26.5L34 39H14L7 26.5Z"];
const TOPS: [&str; 5] = ["M23 8H25V15H23ZM21 6a3 3 0 1 0 6 0a3 3 0 1 0-6 0Z", "M15 7H17V16H15ZM31 7H33V16H31ZM13.5 6a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0ZM29.5 6a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0Z", "M20 14V8H28V14ZM17 8V5H31V8Z", "M23 15V5L32 8L25 11V15Z", "M12 15L10 6L18 12L24 4L30 12L38 6L36 15Z"];
const COATS: [(&str, &str); 10] = [("#0f766e", "#ffd166"), ("#4338ca", "#f9a8d4"), ("#b4430f", "#ffe1a8"), ("#a81c5c", "#fbd34d"), ("#166534", "#fca5a5"), ("#0b5f8f", "#fdba74"), ("#7a2bb8", "#a7f3d0"), ("#7a4a10", "#fde68a"), ("#40506a", "#fb923c"), ("#a01c1c", "#bae6fd")];
/// A small robot, the same one every time for the same agent.
pub fn agent(id: &str, m: Mood) -> Face {
    let n = seed(id);
    let (coat, top) = COATS[n % COATS.len()];
    let mut shapes = vec![(coat.into(), CARD.into()), (top.into(), TOPS[n / 16 % TOPS.len()].into()), ("#fff6ee".to_string(), HEADS[n / 128 % HEADS.len()].into())];
    shapes.extend(looks(m, "#2a0713", 25));
    Face { shapes, word: String::new(), ink: "#ffffff" }
}
/// The person: the one in gold, with the hat of whoever tears the tickets.
pub fn you(m: Mood) -> Face {
    let mut shapes: Vec<(String, String)> = [("#5c1029", CARD), ("#ffc94a", "M11 28a13 13 0 1 0 26 0a13 13 0 1 0-26 0Z"), ("#fcedf0", "M14 18L16 7H32L34 18Z"), ("#c0395f", "M13.5 15.5H34.5L35 19H13Z")].map(|(a, b)| (a.into(), b.into())).into();
    shapes.extend(looks(m, "#2a0713", 27));
    Face { shapes, word: String::new(), ink: "#ffffff" }
}
/// The color an agent's robot wears, for whoever has to tell a few of them apart.
pub fn coat(id: &str) -> &'static str { COATS[seed(id) % COATS.len()].0 }
/// The three that need no brain. A penny in the air, for whoever tosses one.
pub fn penny(m: Mood) -> Face { drawn(&[("#1d5a49", CARD), ("#7fc4a8", "M5.5 14C2.5 20.5 2.5 29.5 5.5 36L7.6 35C5 29 5 21 7.6 15ZM42.5 14C45.5 20.5 45.5 29.5 42.5 36L40.4 35C43 29 43 21 40.4 15Z"), ("#8a4116", "M9 27a15 15 0 1 0 30 0a15 15 0 1 0-30 0Z"), ("#c96f33", "M9 24.5a15 15 0 1 0 30 0a15 15 0 1 0-30 0Z"), ("#f0a367", "M11.8 24.5a12.2 12.2 0 1 0 24.4 0a12.2 12.2 0 1 0-24.4 0Z")], m, 23) }
/// A foam finger, for whoever is with the favorite every time.
pub fn finger(m: Mood) -> Face { drawn(&[("#24439b", CARD), ("#ffb52e", "M13 9.5A4.5 4.5 0 0 1 22 9.5V19H34A4.5 4.5 0 0 1 38.5 23.5V37A7 7 0 0 1 31.5 44H18A7 7 0 0 1 11 37V24Q11 21 13 20Z"), ("#d98a00", "M24 19H25.6V23.5H24ZM30 19H31.6V23.5H30Z")], m, 30) }
/// A house, for whoever is with the home team.
pub fn house(m: Mood) -> Face { drawn(&[("#3f7a3a", CARD), ("#8c2f1b", "M32 8H37V20H32Z"), ("#fff1dc", "M9.5 21H38.5V42H9.5Z"), ("#c8442a", "M24 5L44.5 23.5H3.5Z")], m, 29) }
fn drawn(parts: &[(&str, &str)], m: Mood, y: i32) -> Face {
    let mut shapes: Vec<(String, String)> = parts.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    shapes.extend(looks(m, "#2a0713", y));
    Face { shapes, word: String::new(), ink: "#ffffff" }
}

impl Face {
    /// Only decoration: whoever can't see it has the name right next to it.
    pub fn svg(&self, class: &str) -> Html {
        let size = match self.word.chars().count() { 0..=2 => 25, 3 => 22, _ => 17 };
        html! { svg class={ "face " (class) } viewBox="0 0 48 48" aria-hidden="true" focusable="false" { @for (c, d) in &self.shapes { path fill=(c) d=(d) {} } path.rim d=(CARD) {} @if !self.word.is_empty() { text x="24" y="24.5" fill=(self.ink) font-size=(size) { (self.word) } } } }
    }
    pub fn json(&self) -> Value { json!({ "s": self.shapes, "w": self.word, "i": self.ink }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_team_we_know_has_letters_you_can_read() {
        let l = lock(&KNOWN).clone();
        assert!(l.len() >= 124, "{}", l.len());
        for (name, (tag, a, b)) in l.iter().filter(|x| !x.0.starts_with("test")) {
            assert!((2..=3).contains(&tag.len()) && hex(a) && hex(b), "{name}");
            assert!(apart(a, ink(a)) >= 3.0, "{name}: {}", apart(a, ink(a)));
            assert!(apart(a, b) >= 1.25, "{name}: the two colors look like one, {}", apart(a, b));
        }
        assert_eq!((pick("nba", "Hornets").word.as_str(), pick("nba", "Trail Blazers").word.as_str(), pick("nhl", "Kings").word.as_str()), ("CHA", "POR", "LAK"));
        // A spread is still that team, and two teams never look the same by accident of their name.
        assert_eq!((pick("nba", "Hornets +3.5"), bare("Magic −3.5"), bare("76ers"), bare("Ole Miss")), (pick("nba", "Hornets"), "Magic", "76ers", "Ole Miss"));
        assert_eq!((pick("nba", "Over 207.5").word.as_str(), pick("politics", "Yes").word.as_str()), ("OVER", "YES"));
    }
    #[test]
    fn a_team_nobody_knows_still_has_a_face() {
        for c in SPARE { assert!(apart(c.0, ink(c.0)) >= 4.5 && apart(c.0, c.1) >= 1.25, "{c:?}") }
        assert_eq!((pick("tennis", "Jannik Sinner").word.as_str(), pick("cbb", "St. John’s").word.as_str(), pick("cbb", "é").word.as_str(), pick("cbb", "").word.as_str()), ("SIN", "JOH", "É", ""));
        assert_eq!(pick("cbb", "Gonzaga"), pick("cbb", "Gonzaga"));
        learn("testing", &Team { name: "Owls".into(), tag: Some("owl!!<b>".into()), color: Some(["#1D98B9".into(), "#0096AE".into()]), ..Team::default() });
        let f = pick("testing", "Owls");
        assert_eq!((f.word.as_str(), f.shapes[0].0.as_str()), ("OWLB", "#1d98b9"));
        // What isn't a color never gets into the page, and the ones we know don't change.
        learn("testing", &Team { name: "Bad".into(), tag: Some("BAD".into()), color: Some(["#fff\"/><".into(), "x".into()]), ..Team::default() });
        learn("nba", &Team { name: "Hornets".into(), tag: Some("XXX".into()), color: Some(["#ffffff".into(), "#ffffff".into()]), ..Team::default() });
        assert!(SPARE.iter().any(|c| c.0 == pick("testing", "Bad").shapes[0].0) && pick("nba", "Hornets").word == "CHA");
        // Somebody's name can be anything, and stays text.
        assert!(!pick("cbb", "<script>").svg("").into_string().contains("<script"));
    }
    #[test]
    fn agents_look_like_themselves_and_the_person_like_nobody_else() {
        assert_eq!(agent("claude", Mood::Calm), agent("claude", Mood::Calm));
        assert!(agent("claude", Mood::Up) != agent("claude", Mood::Down) && agent("claude", Mood::Up).shapes[..3] == agent("claude", Mood::Down).shapes[..3]);
        let all: std::collections::HashSet<String> = ["claude", "codex", "gemini", "scout", "hunch", "coin-flip-py", "cursor", "my-script", "claude-2", "claude-3"].iter().map(|x| format!("{:?}", &agent(x, Mood::Calm).shapes[..3])).collect();
        assert!(all.len() >= 9, "{}", all.len());
        assert!(!all.contains(&format!("{:?}", &you(Mood::Calm).shapes[..3])));
        assert_eq!(coat("claude"), agent("claude", Mood::Up).shapes[0].0);
        // The three without a brain don't look like a robot, like the person or like each other, and they feel things too.
        let three = [penny, finger, house].map(|f| { assert!(f(Mood::Up) != f(Mood::Down) && f(Mood::Asleep) != f(Mood::Calm)); f(Mood::Calm).shapes[0].0.clone() });
        assert!(three.iter().all(|c| !COATS.iter().any(|x| x.0 == c) && *c != you(Mood::Calm).shapes[0].0) && three[0] != three[1] && three[1] != three[2] && three[0] != three[2]);
    }
}
