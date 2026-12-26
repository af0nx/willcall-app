//! Reads a list of bets someone brings: cells copied from a spreadsheet, a CSV from anywhere, or lines typed by hand. No network and no clock, so every case can be tested.
//! It never guesses money. A row it can't read for sure comes back with the reason, in words people use.
use crate::{market::clean, orders::{cents, count, money}, time};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The biggest file, and the most rows. Past that, the page says how many it left out.
pub const SIZE: usize = 8 << 20;
pub const ROWS: usize = 10_000;

/* ---------- from bytes to cells ---------- */
/// What a cell is about.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Day, Settled, Placed, Game, Pick, Side, Sport, Price, Cents, Shares, Cost, Units, /* won or lost, in units */ Plus, /* a number, and nobody said of what */ Plain, Fee, Result, Back, Made, /* the winnings, with or without the stake */ Got, Win, Pays, Exit, Out, Live, /* bought, sold or paid out */ Act, Id, Skip }
/// The same, the way the page asks for it.
pub const KINDS: [(Kind, &str); 25] = [(Kind::Skip, "Nothing we need"), (Kind::Day, "The day"), (Kind::Placed, "The day you bet"), (Kind::Settled, "The day it ended"), (Kind::Game, "Game or question"), (Kind::Pick, "What you bet on"), (Kind::Side, "Yes or no"), (Kind::Sport, "Sport"), (Kind::Price, "Price or odds"), (Kind::Cents, "Price in cents"),
    (Kind::Cost, "Dollars you put in"), (Kind::Units, "Units you put in"), (Kind::Plus, "Units won or lost"), (Kind::Shares, "Shares"), (Kind::Fee, "Fee"), (Kind::Result, "How it ended"), (Kind::Back, "Dollars that came back"), (Kind::Made, "Dollars won or lost"), (Kind::Win, "Dollars it would win"), (Kind::Pays, "Dollars it would pay in all"), (Kind::Exit, "Price at the end"), (Kind::Out, "Fee at the end"), (Kind::Live, "Before or during the game"), (Kind::Act, "Bought or sold"), (Kind::Id, "Its number")];
pub type Cells = BTreeMap<Kind, String>;
/// The names lists give their columns, the surest first.
const NAMES: [(Kind, &str); 23] = [
    (Kind::Day, "game date|event date|match date|game starts new york time|date|day|game day|bet date|when|datetime|date time|timestamp|time"), (Kind::Placed, "placed|date placed|placed at|placed on|time placed iso|time placed|open timestamp|opened|opened at|open time|open date|created|created at|trade date|purchase date|bought"),
    (Kind::Settled, "settled|date settled|settled at|settled on|time settled iso|time settled|close timestamp|closed at|close time|close date|resolved|resolved at|settlement date|end date|ended new york time"),
    (Kind::Game, "game|event|match|matchup|match up|teams|fixture|event name|market|market name|marketname|market title|question|title|contest|market ticker|ticker|symbol|contract"),
    (Kind::Pick, "pick|bet|selection|picks|play|wager|what you bet on|bet info|bet name|bet description|description|outcome|token name|tokenname|team|position|prediction|details|what"), (Kind::Side, "side|yes no|direction"), (Kind::Sport, "sport|league|sports|leagues|category|competition"),
    (Kind::Price, "odds|price|american odds|odds american|avg price|average price|entry price|avg entry price|average entry price|price paid|fill price|share price|price per share|price a share|cost per share|price before fee|bet odds|decimal odds|odds decimal|line|juice"), (Kind::Cents, "price cents|cents|avg price cents|entry price cents"),
    (Kind::Shares, "shares|contracts|quantity|qty|number shares|filled|size|count|tokenamount|token amount"), (Kind::Cost, "stake|amount|wagered|risk|risked|bet amount|amount wagered|amount risked|wager amount|bet size|stake amount|total stake|cost|total cost|cost basis|paid|spent|usdcamount|total paid|money|paid with fees"), (Kind::Units, "units|unit|u|stake units|units risked|units wagered"),
    (Kind::Fee, "fee|fees|total fees|open fees|commission|trading fee|trading fees|that and selling fees"), (Kind::Out, "close fees|closing fee|exit fee|sell fee"), (Kind::Result, "how it ended|result|w l|win loss|won lost|outcome result|grade|bet result|status|won|win|hit|settlement|w l p|win lose"),
    (Kind::Back, "payout|total payout|paid out|total return|returned|returns|amount returned|payout amount|settlement value|proceeds|received|collected|came back|got back|credit"), (Kind::Made, "profit|p l|pnl|net|net profit|profit loss|net p l|realized pnl with fees|realized pnl|gain|gain loss|profit amount|net result|won or lost|net gain|total profit"), (Kind::Got, "winnings|return|win amount|amount won|total won"),
    (Kind::Win, "to win|potential win|potential profit|possible win|win potential"), (Kind::Pays, "potential payout|possible payout|to return|potential return|max payout|to pay"), (Kind::Exit, "exit price|sell price|settlement price|close price|final price"), (Kind::Live, "live|in play|in game|timing|live prematch|pregame live|before or during"), (Kind::Act, "action|bought or sold|buy sell|trans code|transaction type|trade type|order side|activity type|activity|transaction|type"),
];
/// When the whole name is new to us, one word of it can be enough.
const WORDS: [(Kind, &str); 14] = [(Kind::Skip, "closing clv balance bankroll running cumulative roi ev without book sportsbook bookmaker"), (Kind::Pays, "payout potential"), (Kind::Price, "odds price"), (Kind::Cost, "stake staked wagered risk risked"), (Kind::Units, "units"), (Kind::Made, "profit pnl"), (Kind::Result, "result status"), (Kind::Fee, "fee fees commission"), (Kind::Sport, "sport league"), (Kind::Day, "date"), (Kind::Shares, "shares contracts"), (Kind::Pick, "pick selection team"), (Kind::Game, "event game match matchup market"), (Kind::Id, "id hash reference")];
fn plain(s: &str) -> String { s.replace('¢', " cents ").to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !["", "usd", "usdc", "dollars", "us", "in", "the", "fp", "my", "your", "of"].contains(w)).collect::<Vec<_>>().join(" ") }
/// What a column is, by its name, and how sure that name is: the lower the surer.
fn named(s: &str) -> Option<(Kind, usize)> {
    if ["+/-", "±", "+/−"].contains(&s.trim()) { return Some((Kind::Made, 0)) }
    let n = plain(s);
    if ["id", "bet id", "order id", "trade id", "ticket", "transaction id", "hash", "confirmation", "bet number", "ref"].contains(&n.as_str()) { return Some((Kind::Id, 0)) }
    NAMES.iter().find_map(|(k, l)| l.split('|').position(|x| x == n).map(|i| (*k, i)))
}
fn hinted(s: &str) -> Option<(Kind, usize)> { let n = plain(s); named(s).or_else(|| WORDS.iter().find(|(_, l)| l.split(' ').any(|w| n.split(' ').any(|x| x == w))).map(|(k, _)| (if *k == Kind::Pays && !n.contains("potential") && !n.contains("possible") { Kind::Back } else { *k }, 50))) }

const PICTURE: &str = "That’s a picture, and this page only reads text. Give your pictures to your AI agent and it can hand the rows over, or type them in.";
/// Bytes to text, or what to do with a file that isn't text.
fn text(b: &[u8]) -> Result<String, String> {
    let is = |s: &[u8]| b.starts_with(s);
    if is(b"\x89PNG") || is(b"\xff\xd8\xff") || is(b"GIF8") || is(b"RIFF") && b.get(8..12) == Some(b"WEBP") || b.get(4..8) == Some(b"ftyp") { return Err(PICTURE.into()) }
    if is(b"PK\x03\x04") || is(b"\xd0\xcf\x11\xe0") { return Err("That’s a spreadsheet file, and this page reads what’s inside it. Open it, copy the rows and paste them here, or save it as CSV and bring that.".into()) }
    if is(b"%PDF") { return Err("That’s a PDF. Open it, copy the rows and paste them here.".into()) }
    let wide = |little: bool| char::decode_utf16(b[2..].chunks_exact(2).map(|c| if little { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })).map(|c| c.unwrap_or('\u{fffd}')).collect::<String>();
    // What Excel on Windows writes when nobody asks it for anything better.
    const OLD: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    let t = if is(b"\xff\xfe") { wide(true) } else if is(b"\xfe\xff") { wide(false) } else { match std::str::from_utf8(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)) { Ok(s) => s.into(), Err(_) => b.iter().map(|x| if (0x80..0xa0).contains(x) { OLD.chars().nth(*x as usize - 0x80).unwrap_or(' ') } else { *x as char }).collect() } };
    let odd = t.chars().filter(|c| c.is_control() && !['\n', '\r', '\t'].contains(c)).count();
    if odd * 50 > t.chars().count() { return Err("That file isn’t text, so there’s nothing here we can read. A CSV works, and so do rows copied from a spreadsheet.".into()) }
    Ok(t.replace("\r\n", "\n").replace('\r', "\n"))
}
/// A page someone saved: only its tables, a row a line.
fn html(t: &str) -> Result<Option<String>, String> {
    let low = t.to_ascii_lowercase();
    if !["<html", "<!doctype", "<table", "<tr", "<body", "<div"].iter().any(|x| low.contains(x)) { return Ok(None) }
    let (mut out, mut at) = (String::new(), 0);
    while let Some(a) = low[at..].find("<tr").map(|i| at + i) {
        let next = low[a + 3..].find("<tr").map_or(low.len(), |i| a + 3 + i);
        let end = low[a + 3..next].find("</tr").map_or(next, |i| a + 3 + i);
        let (mut cell, mut tag) = (String::new(), String::new());
        let (mut cells, mut inside) = (vec![], false);
        for c in t[a..end].chars() {
            match c { '<' => { inside = true; tag.clear() } '>' if inside => { inside = false; let g = tag.to_ascii_lowercase(); if g.starts_with("td") || g.starts_with("th") { cell.clear() } else if g.starts_with("/td") || g.starts_with("/th") { cells.push(clean(&std::mem::take(&mut cell))) } else { cell.push(' ') } } _ if inside => tag.push(c), _ => cell.push(c) }
        }
        let l = cells.join("\t").replace("&nbsp;", " ").replace("&cent;", "¢").replace("&minus;", "-").replace("&amp;", "&");
        if !l.trim().is_empty() { out += &l; out.push('\n') }
        at = next;
    }
    if out.is_empty() { return Err("That’s a web page without a table of bets in it. Open it, copy the rows you see and paste them here.".into()) }
    Ok(Some(out))
}
/// Rows and cells, with the number of the line each row begins at. A quote that never closes is only a character.
fn split(t: &str, by: char) -> Vec<(usize, Vec<String>)> {
    let c: Vec<char> = t.chars().collect();
    let (mut rows, mut row, mut cell, mut i, mut line, mut from) = (vec![], vec![], String::new(), 0, 1, 1);
    while i < c.len() {
        if c[i] == '"' && cell.trim().is_empty() {
            // The closing one has to come soon, and right before the end of a cell.
            let (mut j, mut inside, mut found) = (i + 1, String::new(), false);
            while j < c.len() && j - i < 2000 { if c[j] != '"' { inside.push(c[j]); j += 1 } else if c.get(j + 1) == Some(&'"') { inside.push('"'); j += 2 } else { found = c.get(j + 1).is_none_or(|x| *x == by || *x == '\n' || *x == ' '); break } }
            if found { line += inside.matches('\n').count(); cell = inside; i = j + 1; continue }
        }
        if c[i] == by { row.push(std::mem::take(&mut cell)) } else if c[i] == '\n' { row.push(std::mem::take(&mut cell)); rows.push((from, std::mem::take(&mut row))); line += 1; from = line } else { cell.push(c[i]) }
        i += 1;
    }
    row.push(cell);
    rows.push((from, row));
    // Empty rows, and the line under the names in a table made of dashes.
    rows.retain(|r| r.1.iter().any(|x| x.chars().any(|c| !c.is_whitespace() && !"-=:_".contains(c))));
    rows
}

/// A list as it came, before anyone says what it means. Without columns, every row is a line someone typed.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct List { pub cols: Vec<Kind>, pub head: Vec<String>, pub rows: Vec<(usize, Vec<String>)>, /* rows past the most we take */ pub more: usize }
pub fn open(b: &[u8]) -> Result<List, String> {
    if b.len() > SIZE { return Err("That’s more than 8 MB, which is a lot of bets. Bring it in parts.".into()) }
    let t = text(b)?;
    let page = html(&t)?;
    let t = page.as_deref().unwrap_or(&t);
    if t.trim().is_empty() { return Err("There’s nothing in it. Paste your bets, one in each line.".into()) }
    let mut l = ['\t', ';', '|', ','].into_iter().find_map(|by| table(split(t, by), by)).unwrap_or_else(|| typing(t));
    l.more = l.rows.len().saturating_sub(ROWS);
    l.rows.truncate(ROWS);
    if l.rows.is_empty() { return Err("There’s a first line with names, and no bets under it.".into()) }
    Ok(l)
}
/// Lines someone typed. Text copied from a page has each bet spread over a few lines, with an empty one between bets.
fn typing(t: &str) -> List {
    let list = |rows: Vec<(usize, String)>| List { rows: rows.into_iter().map(|(i, x)| (i, vec![x.chars().take(600).collect()])).collect(), ..List::default() };
    let (mut lines, mut parts, mut new) = (vec![], Vec::<(usize, String)>::new(), true);
    for (i, x) in t.lines().map(str::trim).enumerate() { if x.is_empty() { new = true; continue } lines.push((i + 1, x.to_string())); match parts.last_mut().filter(|p| !new && p.1.len() < 600) { Some(p) => { p.1 += ", "; p.1 += x } None => parts.push((i + 1, x.to_string())) } new = false }
    let whole = |l: &List| cells(l).iter().take(300).filter(|c| c.contains_key(&Kind::Price) && [Kind::Cost, Kind::Shares, Kind::Plain, Kind::Units].iter().any(|k| c.contains_key(k))).count();
    let (each, few) = (parts.len().min(300), parts.len() * 2 <= lines.len());
    let (lines, parts) = (list(lines), list(parts));
    if few && whole(&lines) * 10 < each && whole(&parts) * 2 > each { parts } else { lines }
}
/// Rows that all have the same shape are a table. Its first line may name the columns, and if it doesn't, what's in them can.
fn table(mut rows: Vec<(usize, Vec<String>)>, by: char) -> Option<List> {
    let filled = |r: &[String]| r.iter().filter(|x| !x.trim().is_empty()).count();
    let head = rows.iter().take(30).position(|(_, r)| { let k: Vec<Kind> = r.iter().filter_map(|x| named(x).map(|x| x.0)).collect(); k.len() >= 2 && k.len() * 2 >= filled(r) && k.iter().any(|k| !matches!(k, Kind::Day | Kind::Placed | Kind::Settled | Kind::Game | Kind::Pick | Kind::Side | Kind::Sport | Kind::Id | Kind::Live | Kind::Act)) });
    let wide = rows.iter().take(300).filter(|r| filled(&r.1) >= 3).count();
    // Lines typed with commas in them read better as lines.
    let loose = || { let (mut all, mut open) = (0, 0); for x in rows.iter().take(300).flat_map(|r| r.1.iter().skip(1)) { all += 1; open += x.starts_with(' ') as usize } open * 2 > all || rows.iter().take(300).map(|r| r.1.len()).collect::<HashSet<_>>().len() > 3 };
    if head.is_none() && (wide * 10 < rows.len().min(300) * 6 || by == ',' && loose()) { return None }
    let names: Vec<String> = head.map(|i| { let h = rows[i].1.clone(); rows.drain(..=i); h.iter().map(|x| clean(x).chars().take(40).collect()).collect() }).unwrap_or_default();
    for r in &mut rows { while r.1.len() > names.len().max(1) && r.1.last().is_some_and(|x| x.trim().is_empty()) { r.1.pop(); } for x in &mut r.1 { if x.len() > 600 { *x = x.chars().take(600).collect() } } }
    let n = names.len().max(rows.iter().map(|r| r.1.len()).max().unwrap_or(0)).min(60);
    let mut l = List { cols: vec![Kind::Skip; n], head: names, rows, more: 0 };
    l.cols = if head.is_some() { by_name(&l) } else { by_look(&l) };
    Some(l)
}
/// How many of a column's filled cells are like this, from 0 to 1.
fn share(l: &List, i: usize, f: impl Fn(&str) -> bool) -> f64 { let v: Vec<&str> = l.rows.iter().take(300).filter_map(|r| r.1.get(i)).map(|x| x.trim()).filter(|x| !blank(x)).collect(); if v.is_empty() { 0.0 } else { v.iter().filter(|x| f(x)).count() as f64 / v.len() as f64 } }
fn numeric(s: &str) -> bool { number(s, Sep::Dot).is_ok() || number(s, Sep::Comma).is_ok() }
fn by_name(l: &List) -> Vec<Kind> {
    let mut k: Vec<Option<(Kind, usize)>> = l.head.iter().map(|x| hinted(x)).collect();
    k.resize(l.cols.len(), None);
    for (i, x) in k.iter_mut().enumerate() {
        let Some((kind, _)) = *x else { continue };
        let (won, num) = (share(l, i, |s| ended(s).is_some()), share(l, i, numeric));
        // “Outcome” can be Yes or Won, and “Bet” can be the Lakers or $50. What's in the column decides.
        let moved = share(l, i, |s| act(s).is_some());
        let whole = || share(l, i, |s| act(s) == Some(Act::Buy)) == 0.0 && l.head.iter().any(|x| hinted(x).is_some_and(|x| x.0 == Kind::Exit));
        let new = match kind { /* “settlement” next to the price it began and the price it ended says which bets ran to the end */ Kind::Act if moved < 0.5 || whole() => Kind::Skip, Kind::Side if moved > 0.6 => Kind::Act, Kind::Units if share(l, i, |s| number(s, Sep::Dot).is_ok_and(|n| n.sign)) > 0.3 => Kind::Plus, Kind::Pick | Kind::Side if won > 0.6 => Kind::Result, Kind::Pick if num > 0.8 => Kind::Cost, Kind::Result if num > 0.8 && share(l, i, |s| ["1", "0"].contains(&s)) < 0.9 => Kind::Made, Kind::Price if share(l, i, |s| price(s, Sep::Dot).is_ok() || price(s, Sep::Comma).is_ok()) < 0.4 => Kind::Skip, Kind::Live if share(l, i, |s| live(s).is_some()) < 0.5 => Kind::Skip, Kind::Game if num > 0.8 => Kind::Skip, x => x };
        if new != kind { *x = Some((new, 40)) }
    }
    // “Risk” and “Win” with the result in another column: that's what it would win, also in the rows that lost.
    let said = k.iter().flatten().any(|x| x.0 == Kind::Result);
    for (i, x) in k.iter_mut().enumerate() { if said && l.head.get(i).is_some_and(|h| ["win", "won"].contains(&plain(h).as_str())) && x.is_some_and(|x| x.0 == Kind::Made) { *x = Some((Kind::Win, 40)) } }
    let best = |kind: Kind| k.iter().enumerate().filter_map(|(i, x)| x.filter(|x| x.0 == kind).map(|x| (x.1, i))).min().map(|x| x.1);
    let mut out: Vec<Kind> = (0..k.len()).map(|i| k[i].map_or(Kind::Skip, |x| if best(x.0) == Some(i) { x.0 } else { Kind::Skip })).collect();
    // Whoever bets in units often writes what they won in units too, and then the numbers say so.
    let col = |k: Kind| out.iter().position(|x| *x == k);
    if let (Some(u), Some(m), Some(p), None) = (col(Kind::Units), col(Kind::Made), col(Kind::Price), col(Kind::Cost)) {
        let num = |r: &[String], i: usize| r.get(i).and_then(|x| number(x, Sep::Dot).ok());
        let fits: Vec<bool> = l.rows.iter().take(300).filter_map(|(_, r)| { let (u, m) = (num(r, u)?.v.abs(), num(r, m).filter(|m| m.v != 0.0)?); let p = match price(r.get(p)?, Sep::Dot).ok()? { Price::Sure(p) => p, Price::Bare(x) if x >= 100.0 => american(x), Price::Bare(x) => 1.0 / x }; let want = if m.v < 0.0 { u } else { u * (1.0 / p - 1.0) }; Some(!m.money && (want - m.v.abs()).abs() <= 0.02 + 0.02 * want) }).collect();
        if fits.iter().filter(|x| **x).count() * 2 > fits.len() { out[m] = Kind::Plus }
    }
    out
}
fn by_look(l: &List) -> Vec<Kind> {
    let mut out = vec![Kind::Skip; l.cols.len()];
    let mut words = vec![];
    for i in 0..out.len() {
        let is = |f: &dyn Fn(&str) -> bool| share(l, i, f) >= 0.7;
        let free = |k: Kind| !out.contains(&k);
        out[i] = if is(&|s| day(s).is_some() && !numeric(s)) { if free(Kind::Day) { Kind::Day } else { Kind::Skip } }
            else if free(Kind::Shares) && is(&|s| s.ends_with("shares") || s.ends_with("contracts")) { Kind::Shares }
            else if free(Kind::Act) && is(&|s| act(s).is_some()) && share(l, i, |s| act(s) == Some(Act::Buy)) > 0.0 { Kind::Act }
            else if is(&|s| ended(s).is_some()) { if free(Kind::Result) { Kind::Result } else { Kind::Skip } }
            else if is(&|s| live(s).is_some()) { Kind::Live } else if is(&|s| sport(s).is_some()) { Kind::Sport }
            else if free(Kind::Price) && is(&|s| matches!(price(s, Sep::Dot), Ok(Price::Sure(_)))) || free(Kind::Price) && share(l, i, |s| price(s, Sep::Dot).is_ok()) > 0.9 && share(l, i, |s| number(s, Sep::Dot).is_ok_and(|n| n.sign && !n.money && n.v.abs() >= 100.0)) > 0.3 { Kind::Price }
            else if is(&|s| number(s, Sep::Dot).is_ok_and(|n| n.money && n.sign)) || free(Kind::Made) && is(&|s| numeric(s)) && share(l, i, |s| number(s, Sep::Dot).is_ok_and(|n| n.money && n.sign)) > 0.3 { if free(Kind::Made) { Kind::Made } else { Kind::Skip } }
            else if is(&|s| number(s, Sep::Dot).is_ok_and(|n| n.money)) { if free(Kind::Cost) { Kind::Cost } else if free(Kind::Got) { Kind::Got } else { Kind::Skip } }
            else if is(&|s| numeric(s)) { Kind::Plain } else if is(&|s| s.chars().any(char::is_alphabetic)) { words.push(i); Kind::Skip } else { Kind::Skip };
    }
    // The names of the games, and what they took in them. A column that says the same all the way down is the place they bet at.
    let many = |i: usize| l.rows.iter().take(300).filter_map(|r| r.1.get(i)).collect::<HashSet<_>>().len();
    if let Some(g) = words.iter().copied().find(|i| share(l, *i, |s| versus(s).is_some()) > 0.5) { out[g] = Kind::Game; words.retain(|i| *i != g) }
    if words.iter().any(|i| many(*i) > 1) { words.retain(|i| many(*i) > 1) }
    if let Some(p) = words.iter().copied().max_by_key(|i| (many(*i), usize::MAX - *i)) { out[p] = Kind::Pick; if !out.contains(&Kind::Game) { if let Some(g) = words.iter().copied().filter(|i| *i != p).max_by_key(|i| many(*i)).filter(|i| many(*i) * 3 > l.rows.len().min(300)) { out[g] = Kind::Game } } }
    out
}

/* ---------- one cell ---------- */
fn blank(s: &str) -> bool { matches!(s.trim().to_lowercase().as_str(), "" | "-" | "–" | "—" | "n/a" | "na" | "none" | "null" | "nan" | "#n/a" | "tbd" | "." | "?") }
/// Which mark a list puts before its cents.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Sep { #[default] Dot, Comma, /* some rows one way and some the other */ Both }
#[derive(Clone, Copy, Debug, PartialEq)]
struct Num { v: f64, /* with + or − in front */ sign: bool, money: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bad { Formula, Which, Foreign, Not }
impl Bad { fn say(self, what: &str, s: &str) -> String { let s = line(s, 40); match self { Bad::Formula => format!("{what} is a formula, {s}. Copy the values from your spreadsheet and not the formulas."), Bad::Which => format!("{what} says {s}. We can’t tell if that’s in the thousands or not."), Bad::Foreign => format!("{what} says {s}, and this page only counts dollars."), Bad::Not => format!("We can’t read this as {}: {s}", what.to_lowercase()) } } }
fn number(s: &str, sep: Sep) -> Result<Num, Bad> {
    let t = s.trim().trim_start_matches('\'').chars().filter(|c| !c.is_whitespace()).collect::<String>().replace(['−', '–', '—'], "-").to_lowercase();
    if t.starts_with('=') { return Err(Bad::Formula) }
    if t.contains(['€', '£', '¥']) || ["eur", "gbp", "cad", "aud"].iter().any(|x| t.ends_with(x)) { return Err(Bad::Foreign) }
    let owed = t.starts_with('(') && t.ends_with(')');
    let t = t.trim_matches(['(', ')']);
    let mut u = t.replace("us$", "").replace("usdc", "").replace("usd", "").replace("dollars", "").replace("bucks", "").replace('$', "");
    let money = u.len() != t.len();
    for x in ["shares", "contracts"] { if let Some(x) = u.strip_suffix(x) { u = x.into() } }
    let sign = owed || u.starts_with(['+', '-']);
    let neg = owed || u.starts_with('-');
    if u.starts_with(['+', '-']) { u.remove(0); }
    let k = if u.ends_with('k') && u.len() > 1 { u.pop(); 1000.0 } else { 1.0 };
    if u.is_empty() || u.len() > 18 || !u.chars().any(|c| c.is_ascii_digit()) || !u.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') { return Err(Bad::Not) }
    let threes = |mark: char, s: &str| { let mut p = s.split(mark); p.next().is_some_and(|x| (1..=3).contains(&x.len())) && p.all(|x| x.len() == 3) };
    let plain = match (u.matches('.').count(), u.matches(',').count()) {
        (0, 0) => u.clone(),
        (a, b) if a > 0 && b > 0 => { let (dec, th) = if u.rfind('.') > u.rfind(',') { ('.', ',') } else { (',', '.') }; let (w, d) = u.rsplit_once(dec).ok_or(Bad::Not)?; if w.contains(dec) || d.contains(th) || !threes(th, w) { return Err(Bad::Not) } format!("{}.{d}", w.replace(th, "")) }
        (n, 0) | (0, n) if n > 1 => { let m = if u.contains('.') { '.' } else { ',' }; if !threes(m, &u) { return Err(Bad::Not) } u.replace(m, "") }
        (dot, _) => { let m = if dot == 1 { '.' } else { ',' }; let (w, d) = u.split_once(m).ok_or(Bad::Not)?;
            // 1,250 is a thousand and something to most people here, and not in a list where 12,50 is twelve and a half.
            if d.len() == 3 && (1..=3).contains(&w.len()) && w != "0" && (m == ',' || sep != Sep::Dot) { match (m, sep) { (',', Sep::Dot) | ('.', Sep::Comma) => format!("{w}{d}"), _ => return Err(Bad::Which) } } else { format!("{}.{d}", if w.is_empty() { "0" } else { w }) } }
    };
    let v = plain.parse::<f64>().map_err(|_| Bad::Not)? * k;
    Ok(Num { v: if neg { -v } else { v }, sign, money })
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Price { /* the chance it says, from 0 to 1 */ Sure(f64), /* a number that could be cents, or odds of two kinds */ Bare(f64) }
fn american(x: f64) -> f64 { if x > 0.0 { 100.0 / (x + 100.0) } else { x.abs() / (x.abs() + 100.0) } }
/// 41¢, 0.41, $0.41, −150, +120 and even money. 1.91 depends on the rest of the column.
fn price(s: &str, sep: Sep) -> Result<Price, String> {
    let no = || format!("We can’t read this as a price: {}. Write it like 41¢, −150, +120 or 1.91.", line(s, 40));
    let t = s.trim().trim_start_matches(['\'', '@']).to_lowercase().replace(' ', "");
    if ["even", "evens", "ev", "evn"].contains(&t.as_str()) { return Ok(Price::Sure(0.5)) }
    // 10/11 and 5/2, the way British bookmakers write them.
    if let Some((a, b)) = t.split_once('/') { return match (a.parse::<u32>(), b.parse::<u32>()) { (Ok(a @ 1..=5000), Ok(b @ 1..=5000)) => Ok(Price::Sure(b as f64 / (a + b) as f64)), _ => Err(no()) } }
    if let Some(x) = ["cents", "cent", "¢", "c", "%"].iter().find_map(|x| t.strip_suffix(x)) { return number(x, sep).ok().filter(|n| !n.sign && (0.1..=99.9).contains(&n.v)).map(|n| Price::Sure(n.v / 100.0)).ok_or_else(no) }
    let n = number(&t, sep).map_err(|b| if b == Bad::Not { no() } else { b.say("The price", s) })?;
    match n { Num { v, sign: true, .. } if v.abs() >= 100.0 && v.abs() <= 100_000.0 => Ok(Price::Sure(american(v))), Num { sign: true, .. } => Err(no()), Num { v, .. } if v > 0.0 && v < 1.0 => Ok(Price::Sure(v)), Num { money: true, .. } => Err(no()), Num { v, .. } if v > 1.0 && v <= 100_000.0 => Ok(Price::Bare(v)), _ => Err(no()) }
}
/// How a row says it ended.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ended { Won, Lost, Push, Sold, /* half of it won or lost and the other half came back, or nobody says which */ Half(Option<bool>), Open, /* over, and it doesn't say how */ Over }
fn ended(s: &str) -> Option<Ended> {
    let t = s.trim().trim_matches(['.', '!', '(', ')']).replace(['\u{fe0f}', '_'], " ").to_lowercase();
    let t = t.trim();
    // “SETTLED_WIN” is a win.
    Some(match ["settled ", "graded ", "closed "].iter().find_map(|x| t.strip_prefix(x)).unwrap_or(t).trim_start_matches(['-', ':', ' ']) {
        "w" | "win" | "won" | "wins" | "winner" | "hit" | "✅" | "✔" | "✓" | "☑" | "🟢" => Ended::Won, "l" | "lose" | "loss" | "lost" | "loser" | "miss" | "missed" | "❌" | "✗" | "✘" | "✖" | "🔴" => Ended::Lost,
        "p" | "➖" | "push" | "pushed" | "void" | "voided" | "refund" | "refunded" | "cancelled" | "canceled" | "no action" | "tie" | "tied" | "called off" => Ended::Push, "cashed out" | "cash out" | "cashout" | "cashedout" | "sold" | "cashed-out" | "exited" => Ended::Sold,
        "half won" | "half win" | "won half" => Ended::Half(Some(true)), "half lost" | "half loss" | "lost half" => Ended::Half(Some(false)), "partial" | "paid part" => Ended::Half(None), "open" | "pending" | "active" | "unsettled" | "in progress" | "upcoming" | "placed" | "accepted" | "not settled" | "still open" | "running" | "live" | "⏳" => Ended::Open,
        "settled" | "closed" | "complete" | "completed" | "resolved" | "finished" | "final" | "graded" => Ended::Over, _ => return None })
}
/// During the game, or before it.
fn live(s: &str) -> Option<bool> { match s.trim().to_lowercase().replace(['-', '_'], " ").as_str() { "live" | "in play" | "in game" | "inplay" | "ingame" | "during" | "during the game" | "yes" | "y" | "true" | "1" => Some(true), "pregame" | "pre game" | "prematch" | "pre match" | "before" | "before the game" | "no" | "n" | "false" | "0" => Some(false), _ => None } }
/// A sport by any of its names: the id this app gives it, or a name of its own for one we don't list.
pub fn sport(s: &str) -> Option<&'static str> {
    Some(match plain(s).as_str() {
        "nba" | "basketball nba" | "nba basketball" => "nba", "nfl" | "football nfl" | "nfl football" => "nfl", "nhl" | "hockey" | "ice hockey" | "nhl hockey" => "nhl", "mlb" | "baseball" | "mlb baseball" => "mlb", "cfb" | "ncaaf" | "ncaafb" | "college football" | "ncaa football" => "cfb", "cbb" | "ncaab" | "ncaam" | "ncaamb" | "college basketball" | "ncaa basketball" => "cbb",
        "tennis" | "atp" | "wta" => "tennis", "soccer" | "epl" | "premier league" | "ucl" | "champions league" | "la liga" | "mls" | "serie a" | "bundesliga" => "epl", "politics" | "elections" => "politics", "economy" | "economics" | "macro" => "macro", "crypto" | "bitcoin" | "cryptocurrency" => "crypto", "weather" | "climate" => "climate", "culture" | "entertainment" | "pop culture" => "culture", "finance" | "companies" | "stocks" | "financials" => "finance",
        "wnba" => "WNBA", "ufc" | "mma" => "UFC", "boxing" => "Boxing", "golf" | "pga" => "Golf", "football" => "Football", "basketball" => "Basketball", "f1" | "formula 1" => "F1", "nascar" => "NASCAR", "esports" => "Esports", "cricket" => "Cricket", _ => return None })
}
/// A day as it's written. Two numbers can be a month and a day, or the other way around.
#[derive(Clone, Copy, Debug, PartialEq)]
enum When { /* days since 1970 */ Full(i64), Two(i64, i64, Option<i64>), Month(i64, i64, Option<i64>) }
/// Days since 1970, only if there is such a day.
fn date(y: i64, m: i64, d: i64) -> Option<i64> { let n = time::days(y, m, d); (time::civil(n) == (y, m, d)).then_some(n) }
fn month(s: &str) -> Option<i64> { let s = s.trim_matches(['.', ',']); if s.len() < 3 { return None } ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"].iter().position(|m| m.starts_with(s) || s == "sept" && *m == "september").map(|i| i as i64 + 1) }
/// 3 of “3rd”, and 7 of “7pm”.
fn digits(s: &str) -> &str { s.trim_end_matches(|c: char| c.is_ascii_alphabetic()) }
fn day(s: &str) -> Option<When> {
    let s = s.trim().trim_start_matches('\'').to_lowercase();
    if !s.is_ascii() || s.len() > 45 || !s.contains(|c: char| c.is_ascii_digit()) { return None }
    // A moment is a day in New York, which is how American schedules are written.
    let moment = |ms: i64| When::Full(time::et(ms).n);
    if let Ok(x) = s.parse::<f64>() { return match s.split('.').next().unwrap_or("").len() { 13 => Some(moment(x as i64)), 10 => Some(moment(x as i64 * 1000)), 5 if (30_000.0..70_000.0).contains(&x) => Some(When::Full(x as i64 - 25_569)), 8 if !s.contains('.') => date(s[..4].parse().ok()?, s[4..6].parse().ok()?, s[6..].parse().ok()?).map(When::Full), _ => None } }
    let year = |y: &str| { let v = y.trim_matches(['\'', ',']).parse::<i64>().ok()?; match y.trim_matches(['\'', ',']).len() { 2 => Some(2000 + v), 4 => Some(v), _ => None } };
    let words: Vec<&str> = s.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    if s.as_bytes().get(..5).is_some_and(|b| b[..4].iter().all(u8::is_ascii_digit) && (b[4] == b'-' || b[4] == b'/')) {
        let z = s.to_uppercase().replacen(' ', "T", 1).replace(" UTC", "Z").replace("UTC", "Z").replace(' ', "");
        if let Some(t) = z.contains('T').then(|| time::iso(&z)).flatten() { return Some(moment(t)) }
        let d = s.split([' ', 't']).next()?.replace('/', "-");
        let mut p = d.split('-').map(|x| x.parse::<i64>().ok());
        return date(p.next()??, p.next()??, p.next()??).map(When::Full);
    }
    if let Some(i) = words.iter().position(|w| month(w).is_some()) {
        let number = |w: &&&str| digits(w).parse::<i64>().ok();
        let rest: Vec<i64> = words.iter().enumerate().filter(|(j, w)| *j != i && !w.contains(':')).filter_map(|(_, w)| number(&w)).collect();
        let d = *rest.first()?;
        return (1..=31).contains(&d).then(|| When::Month(month(words[i]).unwrap_or(1), d, rest.get(1).and_then(|y| year(&y.to_string()))));
    }
    // “Wed 12/3”, and an hour after it.
    if words.iter().any(|w| w.starts_with(char::is_alphabetic) && !["am", "pm", "at", "et", "est", "edt", "utc", "gmt"].contains(w) && !["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"].iter().any(|d| w.len() > 1 && d.starts_with(w.trim_end_matches('.')))) { return None }
    let w = words.iter().find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    let p: Vec<&str> = w.split(['/', '-', '.']).collect();
    if !(2..=3).contains(&p.len()) || w.contains(':') { return None }
    let (a, b) = (p[0].parse::<i64>().ok()?, p[1].parse::<i64>().ok()?);
    if !(1..=31).contains(&a) || !(1..=31).contains(&b) || a > 12 && b > 12 { return None }
    Some(When::Two(a, b, match p.get(2) { Some(y) => Some(year(y)?), None => None }))
}
impl When {
    /// Without a year, it's the last time that day came. `last`: the latest day it can be.
    fn on(self, first: bool, last: i64) -> Option<i64> {
        let (m, d, y) = match self { When::Full(n) => return Some(n), When::Month(m, d, y) => (m, d, y), When::Two(a, b, y) => if first { (b, a, y) } else { (a, b, y) } };
        match y { Some(y) => date(y, m, d), None => { let y = time::civil(last).0; (y - 4..=y).rev().find_map(|y| date(y, m, d).filter(|n| *n <= last)) } }
    }
}
/// The two sides of a game, if the text names both.
pub fn versus(s: &str) -> Option<(&str, &str)> { [" at ", " @ ", " vs. ", " vs ", " v ", " AT ", " VS ", " Vs ", " V. ", " v. ", " x "].iter().find_map(|x| s.split_once(x)).map(|(a, b)| (a.trim(), b.trim())).filter(|(a, b)| a.chars().any(char::is_alphabetic) && b.chars().any(char::is_alphabetic)) }
pub fn line(s: &str, n: usize) -> String { let t = clean(s); if t.chars().count() <= n { t } else { format!("{}…", t.chars().take(n - 1).collect::<String>().trim_end()) } }

/* ---------- a line typed by hand ---------- */
/// `12/3 Lakers -150 $50 W`, `Hornets 41c 100 shares lost`: word by word. A number that says nothing about itself goes to `Plain`, and the row asks.
fn typed(s: &str) -> Cells {
    let s = s.replace(['−', '–', '—'], "-").replace(['(', ')', '|', '\t', '•'], " ").replace(" - ", " , ");
    // Each word, and if a comma or a colon ended it.
    let w: Vec<(String, bool)> = s.split_whitespace().map(|x| (x.trim_end_matches([',', ':', ';', '.']).trim_start_matches('*').to_string(), x.ends_with([',', ':', ';']))).collect();
    let low: Vec<String> = w.iter().map(|x| x.0.to_lowercase()).collect();
    let at = |i: usize| low.get(i).map_or("", String::as_str);
    let (mut c, mut parts, mut plain, mut extra) = (Cells::new(), vec![vec![]], vec![], vec![]);
    let num = |s: &str| number(s, Sep::Dot).ok();
    // With a $ on what they put in, “LeBron 25 points” is about points.
    let dollars = low.iter().any(|x| num(x.trim_start_matches('@')).is_some_and(|n| n.money && n.v >= 1.0));
    let mut i = 0;
    while i < w.len() {
        let (t, before, next) = (at(i).trim_start_matches('@').to_string(), if i > 0 { at(i - 1).to_string() } else { String::new() }, at(i + 1));
        let mut took = 1;
        let n = num(&t);
        let dayish = |s: &str| month(s).is_some() && s.len() >= 3 || s.contains('/') && day(s).is_some();
        if t.is_empty() && low[i].is_empty() { if w[i].1 { parts.push(vec![]) } }
        // “Fri Dec 4”
        else if !c.contains_key(&Kind::Day) && t.len() > 2 && ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"].iter().any(|d| d.starts_with(t.as_str())) && dayish(next) {}
        else if !c.contains_key(&Kind::Day) && t.parse::<u8>().is_ok_and(|n| (1..=31).contains(&n)) && next.len() >= 3 && month(next).is_some() && !["over", "under", "o", "u"].contains(&before.as_str()) { took = 2; c.insert(Kind::Day, format!("{next} {t}")); }
        else if !c.contains_key(&Kind::Day) && (month(&t).is_some() && t.len() >= 3 && next.starts_with(|x: char| x.is_ascii_digit()) && num(digits(next)).is_some_and(|n| n.v <= 31.0) || t.contains('/') && matches!(day(&t), Some(When::Two(..))) || t.len() >= 8 && t.contains(['-', '/', '.']) && day(&t).is_some()) {
            let mut d = t.clone();
            if month(&t).is_some() { d = format!("{t} {next}"); took = 2; if at(i + 2).len() == 4 && at(i + 2).starts_with("20") { d += &format!(" {}", at(i + 2)); took = 3 } }
            // The hour isn't about money.
            if at(i + took).contains(':') || digits(at(i + took)).parse::<u8>().is_ok() && at(i + took).ends_with('m') { took += 1; if ["am", "pm"].contains(&at(i + took)) { took += 1 } }
            c.insert(Kind::Day, d);
        }
        else if n.is_some() && ["cents", "cent", "¢", "c"].contains(&next) || price(&t, Sep::Dot).is_ok() && t.ends_with(['¢', 'c', 's', '%']) { let p = format!("{}¢", t.trim_end_matches(|x: char| !x.is_ascii_digit())); let p = if t.ends_with('%') { t.clone() } else { p }; if n.is_some() { took = 2 } put(&mut c, if ["sold", "exit"].contains(&before.as_str()) || i > 1 && at(i - 2) == "sold" { Kind::Exit } else { Kind::Price }, p, &mut extra) }
        else if let (Some(_), "shares" | "share" | "sh" | "shs" | "contracts" | "contract") = (n, next) { took = 2; put(&mut c, Kind::Shares, t, &mut extra) }
        else if ["sh", "x", "shares"].iter().any(|x| t.strip_suffix(x).is_some_and(|x| num(x).is_some())) { put(&mut c, Kind::Shares, t.trim_end_matches(|x: char| !x.is_ascii_digit()).into(), &mut extra) }
        else if let Some(x) = n.filter(|_| ["units", "unit", "u"].contains(&next)).or_else(|| t.strip_suffix('u').and_then(num)) { if n.is_some() { took = 2 } let k = if x.sign && c.contains_key(&Kind::Units) { Kind::Plus } else { Kind::Units }; put(&mut c, k, t.trim_end_matches('u').into(), &mut extra) }
        else if let Some(x) = n.filter(|n| n.money || ["dollars", "bucks"].contains(&next) || before == "win" && i > 1 && at(i - 2) == "to") {
            if !x.money && ["dollars", "bucks"].contains(&next) { took = 2 }
            let role = if ["fee", "fees"].contains(&before.as_str()) || ["fee", "fees"].contains(&at(i + took)) { if ["fee", "fees"].contains(&at(i + took)) { took += 1 } Kind::Fee } else if before == "win" && i > 1 && at(i - 2) == "to" { Kind::Win } else if x.v < 1.0 && !x.sign && !c.contains_key(&Kind::Price) { Kind::Price }
                else if ["returned", "back", "payout", "got", "collected", "received", "out"].contains(&before.as_str()) || before == "for" && i > 1 && ["out", "sold"].contains(&at(i - 2)) || before == "sold" { Kind::Back } else if x.sign || ["profit", "up", "net", "lost", "loss", "down"].contains(&before.as_str()) { Kind::Made } else if ["won", "winnings"].contains(&before.as_str()) { Kind::Got } else if !c.contains_key(&Kind::Cost) { Kind::Cost } else { Kind::Got };
            // “Lost $25” and “down $25” are 25 less.
            put(&mut c, role, if !x.sign && ["lost", "loss", "down"].contains(&before.as_str()) { format!("-{t}") } else { t }, &mut extra)
        }
        else if n.is_some_and(|n| n.sign && n.v.abs() >= 100.0 && n.v.fract() == 0.0) { put(&mut c, Kind::Price, t, &mut extra) }
        else if n.is_some_and(|n| !n.sign && n.v > 0.0 && n.v < 1.0) || ["even", "evens"].contains(&t.as_str()) || !["over", "under", "o", "u", "total"].contains(&before.as_str()) && n.is_some_and(|n| !n.sign && n.v > 1.0 && n.v < 100.0) && t.split_once('.').is_some_and(|(_, d)| (2..=3).contains(&d.len())) && !c.contains_key(&Kind::Price) { put(&mut c, Kind::Price, t, &mut extra) }
        else if ["cashed", "cash", "no", "half", "called", "still"].contains(&t.as_str()) && ended(&format!("{t} {next}")).is_some() && !(t == "half" && ["1st", "first", "2nd", "second"].contains(&before.as_str())) { took = 2; c.insert(Kind::Result, format!("{t} {next}")); }
        else if ["live", "in-game", "ingame", "in-play", "inplay", "pregame", "prematch"].contains(&t.as_str()) { c.insert(Kind::Live, t); }
        else if !["live", "p", "open", "closed", "final", "active", "running", "hit", "miss", "complete"].contains(&t.as_str()) && !(t == "l" && ["angeles", "la"].contains(&before.as_str())) && !(t == "win" && before == "to") && ended(&t).is_some() || i + 1 == w.len() && i > 0 && ["open", "p"].contains(&t.as_str()) && before != "us" { c.insert(Kind::Result, t); }
        else if sport(&t).is_some() && t.is_ascii() && !c.contains_key(&Kind::Sport) && parts.iter().all(Vec::is_empty) { c.insert(Kind::Sport, t); }
        else if n.is_some_and(|n| !n.sign) && !["over", "under", "o", "u", "total", "game", "map", "set", "week", "round", "race", "leg", "top", "first", "last", "period", "inning", "ufc"].contains(&before.as_str()) && !(["leg", "legs", "team", "teams", "way", "pick", "picks", "man"].contains(&next) || dollars && next.starts_with(char::is_alphabetic) && ended(next).is_none() && !["to", "at", "on", "for", "of", "fee", "fees"].contains(&next)) { plain.push(t) }
        else if ["on", "at", "for", "of", "@"].contains(&low[i].as_str()) && (num(next.trim_start_matches('@')).is_some_and(|n| n.v != 0.0) || price(next, Sep::Dot).is_ok()) || i > 0 && ["on", "of"].contains(&t.as_str()) && (num(&before).is_some() || ["shares", "contracts", "share", "contract"].contains(&before.as_str())) || ["+", "&", "plus", "and"].contains(&t.as_str()) && num(next).is_some_and(|n| n.money) || parts.iter().all(Vec::is_empty) && ["i", "bought", "bet", "put", "took", "had", "on"].contains(&t.as_str()) || ["to", "fee", "fees", "profit", "stake", "wager", "wagered", "risk", "risked", "cost", "paid", "payout", "returned", "odds", "win", "sold"].contains(&t.as_str()) && (n.is_none() && (num(next).is_some() || next == "win" || num(&before).is_some() || i + 1 == w.len())) {}
        else { parts.last_mut().unwrap_or(&mut vec![]).push(w[i].0.clone()) }
        if w.get(i + took - 1).is_some_and(|x| x.1) && parts.last().is_some_and(|x| !x.is_empty()) { parts.push(vec![]) }
        i += took;
    }
    let parts: Vec<String> = parts.into_iter().map(|p| p.join(" ")).filter(|p| !p.is_empty()).collect();
    // “Hornets at Magic: Hornets”
    let game = parts.iter().position(|p| versus(p).is_some());
    if let Some(g) = game { c.insert(Kind::Game, parts[g].clone()); }
    let rest = parts.iter().enumerate().filter(|x| Some(x.0) != game).map(|x| x.1.as_str()).collect::<Vec<_>>().join(" ");
    if !rest.is_empty() { c.insert(Kind::Pick, rest); }
    if !plain.is_empty() { c.insert(Kind::Plain, plain.join(" and ")); }
    for (k, v) in extra { c.entry(k).and_modify(|x| *x += &format!(" and {v}")); }
    c
}
fn put(c: &mut Cells, k: Kind, v: String, extra: &mut Vec<(Kind, String)>) { if c.contains_key(&k) { extra.push((k, v)) } else { c.insert(k, v); } }

/* ---------- a row ---------- */
/// What the person says about the whole list, when the list doesn't say it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Opts { /* 3/12 is December 3 */ #[serde(default)] pub first: Option<bool>, /* numbers that say nothing about themselves are shares, or dollars */ #[serde(default)] pub shares: Option<bool>, /* dollars in a unit */ #[serde(default)] pub unit: Option<f64>, /* the fee is part of what they put in */ #[serde(default)] pub inside: bool, /* what never came back is lost */ #[serde(default)] pub lost: bool }
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum End { Open, /* what a share paid */ Paid(f64), /* what came back, in dollars */ Sold(f64) }
/// One bet. `cost` is all they paid, with the fee when the list says it, and `shares` is what it pays if it wins.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Row { pub day: Option<i64>, pub game: String, pub pick: String, /* an id of ours, a name of a sport, or nothing */ pub sport: String, /* the price the way they wrote it */ pub odds: String, pub price: f64, pub shares: f64, pub cost: f64, pub fee: Option<f64>, pub end: End, pub live: Option<bool>, pub id: String }
impl Row {
    pub fn back(&self) -> f64 { match self.end { End::Open => 0.0, End::Paid(p) => cent(p * self.shares), End::Sold(b) => b } }
    pub fn made(&self) -> Option<f64> { (self.end != End::Open).then(|| self.back() - self.cost) }
    pub fn name(&self) -> &str { if self.pick.is_empty() { &self.game } else { &self.pick } }
    /// The same bet, however many times it's brought. How it ended isn't in it, because that changes.
    pub fn key(&self) -> String { key(self.day, self.name(), self.cost / self.shares, self.cost) }
}
pub fn key(day: Option<i64>, name: &str, each: f64, cost: f64) -> String { format!("{}|{}|{:.0}|{:.0}", day.map_or(String::new(), |d| d.to_string()), name.to_lowercase().split_whitespace().filter(|w| !["ml", "moneyline"].contains(w)).flat_map(str::chars).filter(|c| c.is_alphanumeric() || ['+', '-', '.'].contains(c)).collect::<String>(), each * 200.0, cost * 100.0) }
fn cent(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
/// What goes in to win this much. If a whole number of dollars wins exactly that, that's what it was, and the cents are only from rounding.
fn stake(win: f64, p: f64) -> f64 { let c = win * p / (1.0 - p); if cent(c.round() * (1.0 - p) / p) == cent(win) { c.round() } else { cent(c) } }
/// Two amounts that only differ because someone rounded.
fn near(a: f64, b: f64) -> bool { (a - b).abs() <= (0.02 * a.abs().max(b.abs())).max(0.05) }

/// What the whole list says about how it's written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style { sep: Sep, /* None: some dates say one thing and some the other */ pub first: Option<bool>, bare: Option<Bare>, /* some odds have a sign, so 120 is +120 */ signs: bool, /* it has a column for how it ended */ results: bool, /* what it calls a payout is only the winnings */ pub profit: bool, pub undated: bool, pub slashes: bool, /* rows that belong to another one, or to no bet */ pub with: BTreeSet<usize>, /* bets with nothing back, on a list that has rows for it */ pub alone: usize, /* it has columns */ table: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bare { Cents, Decimal }
pub fn style(l: &[Cells], o: &Opts, today: i64) -> Style {
    let all = |k: Kind| l.iter().filter_map(move |c| c.get(&k)).map(|x| x.trim()).filter(|x| !blank(x));
    let money = || [Kind::Price, Kind::Cost, Kind::Back, Kind::Made, Kind::Got, Kind::Fee, Kind::Shares, Kind::Units, Kind::Plus, Kind::Exit].into_iter().flat_map(all);
    let mark = |m: char, other: char| money().filter(|s| numeric(s)).any(|s| { let t: String = s.chars().filter(|c| c.is_ascii_digit() || *c == m || *c == other).collect(); t.rsplit_once(m).is_some_and(|(w, d)| !w.contains(m) && (1..=2).contains(&d.len()) && !d.contains(other)) });
    let sep = match (mark('.', ','), mark(',', '.')) { (false, true) => Sep::Comma, (true, true) => Sep::Both, _ => Sep::Dot };
    // Whose day can only be read one way?
    let two: Vec<(i64, i64, Option<i64>)> = [Kind::Day, Kind::Placed, Kind::Settled].into_iter().flat_map(all).filter_map(|s| match day(s) { Some(When::Two(a, b, y)) => Some((a, b, y)), _ => None }).collect();
    let late = |first: bool| two.iter().any(|(a, b, y)| When::Two(*a, *b, *y).on(first, today).is_some_and(|n| n > today + 60));
    let first = o.first.or(match (two.iter().any(|x| x.0 > 12), two.iter().any(|x| x.1 > 12)) { (true, true) => None, (true, false) => Some(true), (false, true) => Some(false), _ => Some(late(false) && !late(true)) });
    let bare: Vec<f64> = all(Kind::Price).filter_map(|s| match price(s, sep) { Ok(Price::Bare(x)) => Some(x), _ => None }).collect();
    let (parts, small, whole) = (bare.iter().any(|x| x.fract() > 0.001), bare.iter().filter(|x| **x < 15.0).count() * 2 > bare.len(), bare.iter().all(|x| x.fract() < 0.001 && *x < 100.0));
    let mut s = Style { sep, first, bare: if parts && small { Some(Bare::Decimal) } else if whole && !bare.is_empty() && !small { Some(Bare::Cents) } else { None }, signs: all(Kind::Price).any(|s| number(s, sep).is_ok_and(|n| n.sign)) || bare.iter().all(|x| *x >= 100.0), results: all(Kind::Result).next().is_some(), slashes: !two.is_empty(), ..Style::default() };
    // A payout of $33.33 on a $50 bet that won is what it made, and not all that came back.
    let (mut whole, mut part) = (0, 0);
    for c in l.iter().filter(|c| c.get(&Kind::Result).and_then(|x| ended(x)) == Some(Ended::Won)) { if let (Some(Ok(p)), Some(Ok(a)), Some(Ok(b))) = (c.get(&Kind::Price).map(|x| s.chance(x)), c.get(&Kind::Cost).map(|x| number(x, sep)), c.get(&Kind::Back).map(|x| number(x, sep))) { let (a, b) = (a.v.abs(), b.v.abs()); if near(a / p, b) { whole += 1 } else if near(a / p - a, b) { part += 1 } } }
    s.profit = part > 0 && whole == 0;
    s
}
impl Style {
    fn chance(&self, s: &str) -> Result<f64, String> {
        match price(s, self.sep)? { Price::Sure(p) => Ok(p), Price::Bare(x) if x >= 100.0 && x.fract() == 0.0 && self.signs => Ok(american(x)), Price::Bare(x) if self.bare == Some(Bare::Decimal) && x > 1.0 => Ok(1.0 / x), Price::Bare(x) if self.bare == Some(Bare::Cents) && x < 100.0 => Ok(x / 100.0), Price::Bare(_) => Err(format!("We can’t tell what the price {} means. Write it like 41¢, −150, +120 or 1.91.", line(s, 20))) }
    }
}
const UNIT: &str = "This one is in units. Say above how many dollars a unit is.";
/// One bet from its cells, or why not.
pub fn read(c: &Cells, s: &Style, o: &Opts, today: i64) -> Result<Row, String> {
    let get = |k: Kind| c.get(&k).map(|x| x.trim()).filter(|x| !blank(x));
    let amount = |k: Kind, what: &str| get(k).map(|x| number(x, s.sep).map(|n| n.v).map_err(|b| b.say(what, x))).transpose();
    let (pick, game) = (line(get(Kind::Pick).unwrap_or(""), 120), line(get(Kind::Game).unwrap_or(""), 120));
    // An exchange's own file has only a code for the market, and “Yes” would be the name of every bet in it.
    let pick = if pick.is_empty() && let Some(x) = get(Kind::Side).and_then(|_| crate::same::called(&game)) { x } else { pick };
    let pick = match get(Kind::Side) { Some(x) if pick.is_empty() || !pick.to_lowercase().contains(&x.to_lowercase()) && ["yes", "no", "over", "under"].contains(&x.to_lowercase().as_str()) => { let x = match x.to_lowercase().as_str() { "yes" => "Yes".into(), "no" => "No".into(), _ => line(x, 40) }; if pick.is_empty() { x } else { line(&format!("{pick}: {x}"), 120) } } _ => pick };
    if pick.is_empty() && game.is_empty() { return Err("There’s no team or question in this row.".into()) }
    if ["total", "totals", "sum", "average", "grand total"].contains(&pick.to_lowercase().trim_end_matches(':')) && get(Kind::Result).is_none() { return Err("This looks like a total, and not a bet.".into()) }
    let result = match get(Kind::Result) { None => None, Some(x) => Some(match (ended(x), x.to_lowercase().as_str()) { (Some(e), _) => e, (_, "yes" | "y" | "true" | "1") => Ended::Won, (_, "no" | "n" | "false" | "0") => Ended::Lost, _ => return Err(format!("We can’t read how it ended: {}", line(x, 40))) }) };
    // How much went in.
    let (mut cost, mut shares) = (amount(Kind::Cost, "What you put in")?.map(f64::abs), amount(Kind::Shares, "The shares")?.map(f64::abs));
    if let (None, Some(u)) = (cost, amount(Kind::Units, "The units")?) { cost = Some(u.abs() * o.unit.ok_or(UNIT)?) }
    if let Some(x) = get(Kind::Plain) {
        let v = number(x, s.sep).map_err(|_| format!("We can’t tell what these numbers are: {}. {}", line(x, 60), if s.table { "Say above what each column is." } else { "Put a $ on the money and “shares” after the shares." }))?.v;
        match (o.shares, cost, shares) { (None, _, _) => return Err(format!("Is {} dollars or shares? Say it above, for the whole list.", line(x, 20))), (Some(false), None, _) => cost = Some(v), (Some(true), _, None) => shares = Some(v), _ => return Err(format!("We can’t tell what the {} in this row is.", line(x, 20))) }
    }
    let made = match (amount(Kind::Made, "What it won or lost")?, amount(Kind::Plus, "What it won or lost")?) { (None, Some(u)) => Some(u * o.unit.ok_or(UNIT)?), (m, _) => m };
    if [cost, shares].iter().flatten().any(|x| *x <= 0.0) { return Err("It says you put in nothing.".into()) }
    let odds = get(Kind::Cents).map(|x| format!("{}¢", x.trim_end_matches(['¢', 'c']))).or_else(|| get(Kind::Price).map(Into::into)).or_else(|| get(Kind::Pick).and_then(|x| typed(x).remove(&Kind::Price)).filter(|x| !x.contains(" and ")));
    let p = odds.as_deref().map(|x| s.chance(x)).transpose()?;
    let (fee, out) = (amount(Kind::Fee, "The fee")?.map(f64::abs), amount(Kind::Out, "The fee at the end")?.map_or(0.0, f64::abs));
    let got = amount(Kind::Got, "What it won")?.map(f64::abs);
    // At a price, what it won or lost says what went in.
    if let (None, None, None, Some(p)) = (cost, shares, fee, p) { cost = match (amount(Kind::Win, "What it would win")?, made, result) { (Some(w), ..) if w > 0.004 => Some(stake(w, p)), (_, Some(m), Some(Ended::Lost)) if m < -0.004 => Some(-m), (_, Some(m), Some(Ended::Won)) if m > 0.004 => Some(stake(m, p)), _ => None } }
    let paid = amount(Kind::Back, "What came back")?.map(f64::abs);
    let win = match (amount(Kind::Win, "What it would win")?, amount(Kind::Pays, "What it would pay")?) { (Some(w), _) => cost.map(|c| c + w.abs()), (_, Some(p)) => Some(p.abs()), _ => None };
    let won = result == Some(Ended::Won);
    // The fee is on top of what they put in, unless the numbers or the person say it's inside.
    let whole = |c: f64| if o.inside { c } else { c + fee.unwrap_or(0.0) };
    let (n, all, fee) = match (p, shares, cost) {
        (Some(p), Some(n), None) => (n, n * p + fee.unwrap_or(0.0), fee),
        (Some(p), Some(n), Some(c)) => { let (bare, f) = (n * p, fee.unwrap_or(0.0));
            if fee.is_some() && (c - bare - f).abs() <= (c - bare).abs().min(0.02 * c + 0.03) { (n, c, fee) } else if (c - bare).abs() <= 0.005 * bare + 0.02 { (n, c + f, fee) } else if fee.is_none() && c > bare && c - bare <= 0.08 * bare + 0.02 { (n, c, Some(cent(c - bare))) } else { return Err(format!("{} shares at {} are {}, and this row says you put in {}.", count(n), cents(p), money(bare), money(c))) } }
        (Some(p), None, Some(c)) => { let all = whole(c); ((all - fee.unwrap_or(0.0)) / p, all, fee) }
        (None, Some(n), Some(c)) => (n, whole(c), fee),
        (None, None, Some(c)) => { let c = whole(c); let n = win.or(if won { paid.map(|b| if s.profit { b + c } else { b }).or(made.map(|m| c + m)) } else { None }); match n { Some(n) => (n, c, fee), None if won && got.is_some() => return Err("Is that everything that came back, or only what it won? Write the price too, and we can tell.".into()), None => return Err("There’s no price in this row, and without it we can’t say how likely this bet was.".into()) } }
        (_, None, None) => return Err("There’s nothing in this row that says how much you put in.".into()),
        (None, Some(_), None) => return Err("There’s no price in this row, and without it we can’t say what it cost.".into()),
    };
    if !(0.01..=1_000_000.0).contains(&all) || !n.is_finite() || n > 100_000_000.0 { return Err("One bet goes from 1¢ to $1,000,000.".into()) }
    if n <= all { return Err(format!("It cost {} and could only pay {}. One of the two is wrong.", money(all), money(n))) }
    // What came out of it.
    let exit = get(Kind::Exit).map(|x| price(x, s.sep).map(|p| match p { Price::Sure(p) => p, Price::Bare(x) => x / 100.0 }).or_else(|e| match number(x, s.sep) { Ok(n) if n.v == 0.0 || n.v == 1.0 => Ok(n.v), _ => Err(e) })).transpose()?;
    let back = paid.map(|b| if s.profit && won { b + all } else { b }).or(made.map(|m| all + m)).or(match got { Some(g) if result == Some(Ended::Half(Some(true))) => Some(if near(g, (n - all) / 2.0) { all + g } else { g }), Some(g) if near(g, n) => Some(g), Some(g) if near(g, n - all) => Some(all + g), Some(g) if g < 0.005 => Some(0.0), Some(g) => return Err(format!("It should pay {} in all, {} of it winnings, and this row says {}.", money(n), money(n - all), money(g))), None => None }).or(exit.map(|x| n * x - out));
    let (mut n, mut odd) = (n, None);
    let full = |b: f64| if shares.is_some() { (n, End::Paid((b / n).min(1.0))) } else { (b, End::Paid(1.0)) };
    let end = match (result, back) {
        (Some(Ended::Open), _) => End::Open,
        (Some(Ended::Won), None) => End::Paid(1.0),
        (Some(Ended::Won), Some(b)) if near(b, n) || fee.is_some() && b < n && b > n * 0.9 => { let (m, e) = full(b); odd = Some(m); e }
        (Some(Ended::Won), Some(b)) if b < 0.005 => return Err("It says it won, and that nothing came back.".into()),
        (Some(Ended::Won), Some(b)) => return Err(format!("It says it won. At that price {} comes back, and this row says {}.", money(n), money(b))),
        (Some(Ended::Lost), Some(b)) if b > (0.02 * all).max(0.05) && !(made == Some(0.0) && paid.is_none()) => return Err(format!("It says it lost, and that {} came back.", money(b))),
        (Some(Ended::Lost), _) => End::Paid(0.0),
        (Some(Ended::Push), Some(b)) if !near(b, all) => return Err(format!("It says it was called off. Then {} comes back, and this row says {}.", money(all), money(b))),
        (Some(Ended::Push), _) => End::Paid(all / n),
        (Some(Ended::Sold), None) => return Err("It was sold or cashed out, and this row doesn’t say for how much.".into()),
        (Some(Ended::Half(Some(won))), None) => End::Sold(cent(if won { (all + n) / 2.0 } else { all / 2.0 })),
        (Some(Ended::Half(None)), None) => return Err("It paid a part, and this row doesn’t say how much.".into()),
        (Some(Ended::Sold | Ended::Half(_)), Some(b)) => End::Sold(cent(b.max(0.0))),
        (Some(Ended::Over), None) => return Err("It’s over, and this row doesn’t say how it ended.".into()),
        (None, None) => End::Open,
        // A spreadsheet takes the stake away before the game ends. Whoever types −$10 lost it.
        (None, Some(b)) if s.results && s.table && (b < 0.005 || near(b, all)) => End::Open,
        (_, Some(b)) if near(b, n) => { let (m, e) = full(b); odd = Some(m); e }
        (_, Some(b)) if b < 0.05 => End::Paid(0.0),
        (_, Some(b)) if (b - all).abs() < 0.005 => End::Paid(all / n),
        (_, Some(b)) => End::Sold(cent(b.max(0.0))),
    };
    if let Some(m) = odd.filter(|m| *m > all) { n = m }
    // When it was. A game's own day says the most, and the day they bet the least.
    let mut when = None;
    for (k, late) in [(Kind::Day, false), (Kind::Settled, true), (Kind::Placed, false)] { if let Some(x) = get(k).filter(|_| when.is_none()) {
        let d = day(x).ok_or_else(|| format!("We can’t read this day: {}", line(x, 40)))?;
        let first = match (d, s.first) { (When::Two(a, b, _), None) if a <= 12 && b <= 12 && a != b => return Err(format!("Some days in your list are written day first and some month first, so we can’t tell which one {} is.", line(x, 20))), (When::Two(a, _, _), None) => a > 12, (_, f) => f.unwrap_or(false) };
        // Without a year, a bet that's over is in the past.
        let n = d.on(first, if end == End::Open { today + 60 } else { today }).ok_or_else(|| format!("There’s no such day: {}", line(x, 20)))?;
        // A game that settles after midnight was the night before.
        when = Some(n - (late && matches!(d, When::Full(_)) && early(x)) as i64);
    } }
    if when.is_some_and(|d| !(7300..=today + 400).contains(&d)) { return Err("That day is too far away to be right.".into()) }
    if end != End::Open && when.is_some_and(|d| d > today + 1) { return Err("It’s over already, and its day hasn’t come yet.".into()) }
    let kind = get(Kind::Sport).map_or(String::new(), |x| sport(x).map_or_else(|| line(x, 40), Into::into));
    let id = get(Kind::Id).filter(|x| x.len() >= 6 && x.chars().any(|c| c.is_ascii_digit())).map_or(String::new(), |x| line(x, 80));
    Ok(Row { day: when, game, pick, sport: kind, odds: line(odds.as_deref().unwrap_or(""), 20), price: (all - fee.unwrap_or(0.0)) / n, shares: cent(n).max(0.01), cost: cent(all), fee: fee.map(cent), end, live: get(Kind::Live).and_then(live), id })
}
/// Six hours or less into its day, in New York.
fn early(s: &str) -> bool { let s = s.trim(); let t = s.to_uppercase().replacen(' ', "T", 1).replace(" UTC", "Z"); time::iso(&t).map(|x| time::et(x).h).or_else(|| match s.len() { 10 => s.parse::<i64>().ok().map(|x| time::et(x * 1000).h), 13 => s.parse::<i64>().ok().map(|x| time::et(x).h), _ => None }).is_some_and(|h| h < 6) }

/* ---------- a row when you buy, and another when it comes back ---------- */
/// What a row is about, on a list that has one for each time money moved.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act { Buy, Sell, /* what it paid at the end */ Paid, /* a deposit, a reward */ Other }
fn act(s: &str) -> Option<Act> {
    Some(match plain(s).as_str() {
        "buy" | "bought" | "bto" | "buy to open" | "purchase" | "purchased" | "market buy" | "limit buy" => Act::Buy, "sell" | "sold" | "sale" | "stc" | "sell to close" | "market sell" | "limit sell" => Act::Sell, "redeem" | "redeemed" | "redemption" | "claim" | "claimed" | "settlement" | "settled" | "payout" | "paid out" => Act::Paid,
        "deposit" | "deposited" | "ach" | "wire" | "withdraw" | "withdrawal" | "withdrawn" | "transfer" | "reward" | "rewards" | "bonus" | "interest" | "yield" | "rebate" | "maker rebate" | "referral" => Act::Other, _ => return None })
}
/// Everything about one bet, added up on the first row that bought.
struct Pair { first: usize, last: usize, buys: usize, game: String, pick: String, n: f64, left: f64, cost: f64, fee: f64, back: f64, over: bool, /* something came back, and we can't read it */ lame: bool }
/// Which rows are the same bet, reading from the oldest. `wrong`: rows that can't be put with any, and why.
fn pairs(c: &[Cells], sep: Sep, inside: bool, down: bool) -> (Vec<Pair>, BTreeSet<usize>, HashMap<usize, String>) {
    let (mut l, mut with, mut wrong): (Vec<Pair>, _, _) = (vec![], BTreeSet::new(), HashMap::new());
    for i in (0..c.len()).map(|i| if down { c.len() - 1 - i } else { i }) {
        let num = |k: Kind| c[i].get(&k).filter(|x| !blank(x)).and_then(|x| number(x, sep).ok()).map(|n| n.v.abs());
        let name = |k: Kind| c[i].get(&k).map_or(String::new(), |x| clean(x).to_lowercase());
        let (n, p, game, pick) = (num(Kind::Shares), c[i].get(&Kind::Price).and_then(|x| match (price(x, sep), number(x, sep)) { (Ok(Price::Sure(p)), _) => Some(p), /* what a share pays at the end */ (_, Ok(n)) if n.v == 0.0 || n.v == 1.0 => Some(n.v), _ => None }), name(Kind::Game), name(Kind::Pick));
        let (usd, fee) = (num(Kind::Cost).or(num(Kind::Back)).or(n.zip(p).map(|(n, p)| n * p)), num(Kind::Fee).unwrap_or(0.0));
        let at = |l: &[Pair], pick: &str| l.iter().rposition(|x| !x.over && x.game == game && x.pick == pick);
        match c[i].get(&Kind::Act).map(|x| (x, act(x))) {
            None => { wrong.insert(i, "This row doesn’t say if you bought or sold.".into()); }
            Some((x, None)) => { wrong.insert(i, format!("We don’t know what this row did to your bets: {}", line(x, 40))); }
            Some((_, Some(Act::Other))) => { with.insert(i); }
            Some((_, Some(Act::Buy))) => { let (Some(n), Some(usd)) = (n.or(usd.zip(p).filter(|x| x.1 > 0.0).map(|(c, p)| c / p)), usd) else { continue }; match at(&l, &pick) { Some(k) => { let x = &mut l[k]; (x.last, x.buys, x.n, x.left, x.cost, x.fee) = (i, x.buys + 1, x.n + n, x.left + n, x.cost + usd, x.fee + fee); with.insert(i); } None => l.push(Pair { first: i, last: i, buys: 1, game, pick, n, left: n, cost: usd, fee, back: 0.0, over: false, lame: false }) } }
            Some((_, Some(a))) => {
                // What pays out at the end often doesn't say which side won, and the shares do.
                let all: Vec<usize> = (0..l.len()).filter(|k| !l[*k].over && l[*k].game == game).collect();
                let k = at(&l, &pick).or_else(|| if a == Act::Sell || !pick.is_empty() && !game.is_empty() && !["yes", "no"].contains(&pick.as_str()) && all.is_empty() { None } else if let [k] = all[..] { Some(k) } else { let m: Vec<usize> = all.iter().copied().filter(|k| usd.is_some_and(|b| near(b, l[*k].left))).collect(); if let [k] = m[..] { Some(k) } else { None } });
                let (Some(k), Some(usd)) = (k, usd) else { for j in k.map_or(all.clone(), |k| vec![k]) { l[j].lame = true } wrong.insert(i, if usd.is_none() { "This row doesn’t say how much came back." } else if all.is_empty() { "This is what came back from a bet, and no row says what you bought." } else { "We can’t tell which of your bets this came back from." }.into()); continue };
                let (x, n) = (&mut l[k], n.or(p.filter(|p| *p > 0.0).map(|p| usd / p)));
                if a == Act::Sell { match n { None => { x.lame = true; wrong.insert(i, "This sale doesn’t say how many shares.".into()); continue } Some(n) if n > x.left * 1.005 + 0.01 => { x.lame = true; wrong.insert(i, format!("This sold {} shares, and the rows before it only bought {}.", count(n), count(x.left))); continue } Some(n) => x.left -= n } } else { x.left = 0.0 }
                x.back += (usd - if inside { 0.0 } else { fee }).max(0.0);
                x.over = x.left <= x.n * 0.005 + 0.01;
                with.insert(i);
            }
        }
    }
    (l, with, wrong)
}
/// Makes one bet of all the rows about it. Lists with one row for each bet stay as they are.
fn pair(c: &mut [Cells], s: &mut Style, o: &Opts) -> HashMap<usize, String> {
    if !c.iter().any(|c| c.get(&Kind::Act).is_some_and(|x| act(x).is_some_and(|a| a != Act::Buy))) { return HashMap::new() }
    // Some lists begin with the newest. The right way up is the one where less comes back from nowhere.
    let (a, b) = (pairs(c, s.sep, o.inside, false), pairs(c, s.sep, o.inside, true));
    let (l, with, mut wrong) = if b.2.len() < a.2.len() { b } else { a };
    s.with = with;
    for x in l {
        let day = c[x.last].get(&Kind::Day).cloned();
        let r = &mut c[x.first];
        if x.buys > 1 { for k in [Kind::Price, Kind::Cents, Kind::Fee] { r.remove(&k); } r.insert(Kind::Cost, format!("{:.2}", x.cost)); r.insert(Kind::Shares, format!("{:.4}", x.n)); if x.fee > 0.0 { r.insert(Kind::Fee, format!("{:.2}", x.fee)); } if let Some(d) = day { r.insert(Kind::Day, d); } }
        if x.lame { wrong.insert(x.first, "Something came back from this one, in a row we couldn’t put with it. Say here how it ended.".into()); }
        else if x.over || x.back > 0.0 && o.lost { r.insert(Kind::Back, format!("{:.2}", x.back)); }
        else if x.back > 0.0 { wrong.insert(x.first, format!("You sold {} of {} shares, and no row says what became of the rest.", count(x.n - x.left), count(x.n))); }
        else { s.alone += 1; if o.lost { r.insert(Kind::Result, "lost".into()); } }
    }
    wrong
}

/// Every row as cells, by the columns the list has or the person chose.
pub fn cells(l: &List) -> Vec<Cells> {
    l.rows.iter().map(|(_, r)| {
        if l.cols.is_empty() { return typed(r.first().map_or("", String::as_str)) }
        let mut c = Cells::new();
        for (k, x) in l.cols.iter().zip(r).filter(|x| *x.0 != Kind::Skip && !x.1.trim().is_empty()) { c.entry(*k).and_modify(|v| *v += &format!(" and {}", x.trim())).or_insert_with(|| x.trim().to_string()); }
        // “W +$35.71” in the column of how it ended.
        if let Some(x) = c.get(&Kind::Result).filter(|x| ended(x).is_none() && x.contains(' ')).cloned() { let mut t = typed(&x); if let Some(r) = t.remove(&Kind::Result) { c.insert(Kind::Result, r); for k in [Kind::Made, Kind::Got, Kind::Back] { if let (Some(v), false) = (t.remove(&k).or(if k == Kind::Got { t.remove(&Kind::Cost) } else { None }), c.contains_key(&k)) { c.insert(k, v); } } } }
        c
    }).collect()
}
/// The day inside a name like “Hornets at Magic, Dec 23”, if there's one.
pub fn dated(s: &str, last: i64) -> Option<i64> { typed(s).get(&Kind::Day).and_then(|x| day(x)).and_then(|d| d.on(false, last + 60)) }
/// The whole way, from what they pasted.
pub fn rows(l: &List, o: &Opts, today: i64) -> (Vec<Result<Row, String>>, Style) {
    let mut c = cells(l);
    let mut s = Style { table: !l.cols.is_empty(), ..style(&c, o, today) };
    let wrong = pair(&mut c, &mut s, o);
    let r: Vec<_> = c.iter().enumerate().map(|(i, c)| wrong.get(&i).map_or_else(|| read(c, &s, o, today), |w| Err(w.clone()))).collect();
    s.undated = r.iter().flatten().any(|r| r.day.is_none());
    (r, s)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// December 26, 2026.
    const TODAY: i64 = 20_813;
    fn go(t: &str, o: &Opts) -> Vec<Result<Row, String>> { rows(&open(t.as_bytes()).unwrap(), o, TODAY).0 }
    fn all(t: &str) -> Vec<Row> { go(t, &Opts::default()).into_iter().map(|r| r.unwrap_or_else(|e| panic!("{e}\n{t}"))).collect() }
    fn one(t: &str) -> Row { all(t).remove(0) }
    fn why(t: &str) -> String { go(t, &Opts::default()).remove(0).expect_err(t) }
    /// Day, name, cost, what it pays and what came back.
    fn sum(r: &Row) -> (String, String, f64, f64, Option<f64>) { (r.day.map_or(String::new(), |d| { let (y, m, d) = time::civil(d); format!("{y}-{m}-{d}") }), r.name().into(), r.cost, r.shares, r.made().map(cent)) }
    fn is(r: &Row, day: &str, name: &str, cost: f64, pays: f64, made: Option<f64>) { assert_eq!(sum(r), (day.into(), name.into(), cost, pays, made)) }
    #[test]
    fn the_day_the_tests_live_in() { assert_eq!(time::civil(TODAY), (2026, 12, 26)) }
    #[test]
    fn lines_the_way_people_type_them() {
        is(&one("12/3 Lakers -150 $50 W"), "2026-12-3", "Lakers", 50.0, 83.33, Some(33.33));
        is(&one("Hornets 41c 100 shares lost"), "", "Hornets", 41.0, 100.0, Some(-41.0));
        is(&one("Lakers -3.5 -110 $55 L"), "", "Lakers -3.5", 55.0, 105.0, Some(-55.0));
        is(&one("12/30 Over 218.5 -110 $11 won"), "2025-12-30", "Over 218.5", 11.0, 21.0, Some(10.0));
        is(&one("Dec 3, 2025 Celtics at Knicks: Knicks +120 $100 L"), "2025-12-3", "Knicks", 100.0, 220.0, Some(-100.0));
        is(&one("12/3 7:30 PM NBA Hornets @ Magic - Hornets 1.91 $20 push"), "2026-12-3", "Hornets", 20.0, 38.2, Some(0.0));
        is(&one("$50 on the Bills at -150, won"), "", "the Bills", 50.0, 83.33, Some(33.33));
        is(&one("Lakers ML −150 $50 cashed out $30"), "", "Lakers ML", 50.0, 83.33, Some(-20.0));
        is(&one("Los Angeles L 62¢ 100 shares W"), "", "Los Angeles L", 62.0, 100.0, Some(38.0));
        is(&one("Lakers -150 $50 won $33.33"), "", "Lakers", 50.0, 83.33, Some(33.33));
        is(&one("Lakers -150 $50 won $83.33"), "", "Lakers", 50.0, 83.33, Some(33.33));
        is(&one("Lakers -150 $50 +$33.33"), "", "Lakers", 50.0, 83.33, Some(33.33));
        is(&one("3-leg parlay +595 $10 ❌"), "", "3-leg parlay", 10.0, 69.5, Some(-10.0));
        is(&one("Sinner vs Alcaraz: Sinner 55 cents 20 shares ✅"), "", "Sinner", 11.0, 20.0, Some(9.0));
        is(&one("Hornets 41¢ 100 shares"), "", "Hornets", 41.0, 100.0, None);
        is(&one("Fri Dec 4 Lakers -150 $50 W"), "2026-12-4", "Lakers", 50.0, 83.33, Some(33.33));
        is(&one("5 Dec Heat EVEN $10 W"), "2026-12-5", "Heat", 10.0, 20.0, Some(10.0));
        let r = one("live Lakers $0.41 200 shares fee $3.36 lost");
        assert_eq!((r.cost, r.fee, r.live, r.back()), (85.36, Some(3.36), Some(true), 0.0));
        let r = one("Bought 100 contracts of Hornets at $0.41 for $41.00 + $1.68 fee, lost");
        assert_eq!((r.name(), r.cost, r.fee, r.back()), ("Hornets", 42.68, Some(1.68), 0.0));
        let r = one("12/3 Hornets at Magic, Hornets, 41c, 100 shares, lost");
        assert_eq!((r.game.as_str(), r.pick.as_str(), r.cost), ("Hornets at Magic", "Hornets", 41.0));
        // Numbers that belong to the words, and the way people say what they lost.
        is(&one("3 leg parlay +600 $5 L"), "", "3 leg parlay", 5.0, 35.0, Some(-5.0));
        is(&one("LeBron 25 points -110 $11 W"), "", "LeBron 25 points", 11.0, 21.0, Some(10.0));
        is(&one("Suns +120 $25 lost $25"), "", "Suns", 25.0, 55.0, Some(-25.0));
        is(&one("Suns +120 lost $25"), "", "Suns", 25.0, 55.0, Some(-25.0));
        is(&one("-150 $50 Lakers first half won"), "", "Lakers first half", 50.0, 83.33, Some(33.33));
        for t in ["Arsenal +100 $10 half won $15", "Arsenal +100 $10 half won $5", "Arsenal +100 $10 half won"] { is(&one(t), "", "Arsenal", 10.0, 20.0, Some(5.0)) }
        is(&one("Arsenal +100 $10 half lost"), "", "Arsenal", 10.0, 20.0, Some(-5.0));
        is(&all("Nets -110 $11 W\nHawks +150 $10 -$10")[1], "", "Hawks", 10.0, 25.0, Some(-10.0));
        // Copied from a page, where a bet takes a few lines.
        let l = all("Lakers\n-150\nMoneyline\nCeltics @ Lakers\nWager: $50.00\nPaid: $83.33\nWON\n\nOver 218.5\n-110\nTotal\nHornets @ Magic\nWager: $11.00\nLOST\n");
        is(&l[0], "", "Lakers Moneyline", 50.0, 83.33, Some(33.33));
        assert!(l.len() == 2 && l[0].game == "Celtics @ Lakers" && l[1].game == "Hornets @ Magic" && l[1].made() == Some(-11.0), "{l:?}");
        // Plain numbers wait for an answer, and one answer is enough for the whole list.
        assert!(why("Lakers -150 50 W").contains("Is 50 dollars or shares?"));
        let o = Opts { shares: Some(false), ..Opts::default() };
        is(&go("Lakers -150 50 W", &o)[0].clone().unwrap(), "", "Lakers", 50.0, 83.33, Some(33.33));
        is(&go("I bought 100 Hornets at 41¢", &Opts { shares: Some(true), ..Opts::default() })[0].clone().unwrap(), "", "Hornets", 41.0, 100.0, None);
        assert!(why("Lakers -150 2u W").contains("what one unit is") || why("Lakers -150 2u W").contains("how many dollars a unit is"));
        is(&go("Lakers -150 2u W +1.33u", &Opts { unit: Some(25.0), ..Opts::default() })[0].clone().unwrap(), "", "Lakers", 50.0, 83.25, Some(33.25));
        is(&go("Lakers -150 50 to win 33.33 won", &o)[0].clone().unwrap(), "", "Lakers", 50.0, 83.33, Some(33.33));
    }
    #[test]
    fn a_spreadsheet_with_names_on_its_columns() {
        let t = "My bets 2026\n\nDate\tBet\tOdds\tStake\tResult\tProfit\n7/12\tLakers ML\t-140\t$50\tW\t+$35.71\n7/13\tOver 218.5\t-110\t$25\tL\t-$25.00\n7/14\t3-leg parlay\t595\t$10\tL\t-$10.00\n7/15\tCeltics\tEVEN\t$1,250.00\tPush\t$0.00\n7/16\tHeat\t-120\t$60\t\t\nTotal\t\t\t$1,395.00\t\t$0.71\n";
        let l = go(t, &Opts::default());
        is(l[0].as_ref().unwrap(), "2026-7-12", "Lakers ML", 50.0, 85.71, Some(35.71));
        is(l[1].as_ref().unwrap(), "2026-7-13", "Over 218.5", 25.0, 47.73, Some(-25.0));
        is(l[2].as_ref().unwrap(), "2026-7-14", "3-leg parlay", 10.0, 69.5, Some(-10.0));
        is(l[3].as_ref().unwrap(), "2026-7-15", "Celtics", 1250.0, 2500.0, Some(0.0));
        is(l[4].as_ref().unwrap(), "2026-7-16", "Heat", 60.0, 110.0, None);
        assert!(l.len() == 6 && l[5].is_err());
        // In units, and what it won is in units as well. Another only says what came of it.
        let (w, o) = ("Date\tPick\tOdds\tUnits\tResult\t+/-\n12/1\tLakers\t-150\t1.5\tW\t+1.00\n12/2\tBills -3.5\t-110\t1\tL\t-1.00\n12/3\tDuke\t+200\t0.5\tW\t+1.00\n", Opts { unit: Some(20.0), ..Opts::default() });
        assert!(why(w).contains("how many dollars a unit is"));
        let sums = |l: Vec<Result<Row, String>>| l.into_iter().map(|r| r.map(|r| (r.cost, cent(r.made().unwrap()))).unwrap()).collect::<Vec<_>>();
        assert_eq!(sums(go(w, &o)), [(30.0, 20.0), (20.0, -20.0), (10.0, 20.0)]);
        assert_eq!(sums(go("Date\tPick\tOdds\tResult\tUnits\n12/1\tLakers\t-150\tW\t+1.00\n12/2\tBills -3.5\t-110\tL\t-1.10\n12/3\tHeat\t+100\tP\t0\n", &o)[..2].to_vec()), [(30.0, 20.0), (22.0, -22.0)]);
        // The way a table is written in a post, and a push by its sign.
        assert_eq!(sums(go("| Date | Pick | Odds | Risk | W/L |\n|------|:----|---:|---|---|\n| 12/1 | Lakers ML | -150 | $50 | W |\n| 12/2 | Heat | +100 | $20 | ➖ |\n", &Opts::default())), [(50.0, 33.33), (20.0, 0.0)]);
        // What it would win at a price says what went in.
        assert_eq!(sums(go("Pick,Odds,To Win,Result\nLakers,-150,33.33,W\nHeat,+130,26,L\n", &Opts::default())), [(50.0, 33.33), (20.0, -20.0)]);
        // The way British bookmakers write odds.
        assert_eq!(sums(go("Date,Bet,Odds,Stake,Result\n12/1/2026,Arsenal,10/11,11,W\n12/2/2026,Chelsea,5/2,10,L\n12/3/2026,Everton,evens,10,W\n", &Opts::default())), [(11.0, 10.0), (10.0, -10.0), (10.0, 10.0)]);
        // Risk and win, the way a sportsbook shows a bet.
        assert_eq!(sums(go("Date,Bet,Risk,Win,Result\n12/1/2026,Lakers,50,33.33,Won\n12/2/2026,Heat,20,26,Lost\n", &Opts::default())), [(50.0, 33.33), (20.0, -20.0)]);
        // Numbers with no names over them wait until the person says what they are.
        assert!(why("12/1\tLakers\t-150\t50\t83.33\n12/2\tHeat\t+120\t25\t0\n").contains("Say above what each column is"));
        // The same without its first line, the way most people copy it.
        let u: String = t.lines().skip(3).take(4).map(|x| format!("{x}\n")).collect();
        for (a, b) in all(&u).iter().zip(&l) { assert_eq!(sum(a), sum(b.as_ref().unwrap())) }
    }
    #[test]
    fn a_csv_from_an_exchange() {
        // The way a tool people use writes their Kalshi history. The numbers are made up.
        let t = "type,quantity_fp,market_ticker,side,entry_price_dollars,exit_price_dollars,open_fees_dollars,close_fees_dollars,realized_pnl_without_fees_dollars,realized_pnl_with_fees_dollars,close_timestamp,open_timestamp\n\
            settlement,100.00,KXNBAGAME-26DEC23CHAORL-CHA,yes,0.4100,1.0000,1.7000,0.0000,59.0000,57.3000,2026-12-24T03:10:00Z,2026-12-23T22:00:00Z\n\
            settlement,50.00,KXNBAGAME-26DEC23CHAORL-ORL,no,0.4000,0.0000,0.8400,0.0000,-20.0000,-20.8400,2026-12-24T03:10:00Z,2026-12-23T22:00:00Z\n\
            trade,10.00,KXFED-26DEC-T4.25,yes,0.5000,0.7000,0.1800,0.1500,2.0000,1.6700,2026-12-10T19:00:00Z,2026-12-01T15:00:00Z\n";
        let l = all(t);
        is(&l[0], "2026-12-23", "Hornets: Yes", 42.7, 100.0, Some(57.3));
        is(&l[1], "2026-12-23", "Magic: No", 20.84, 50.0, Some(-20.84));
        is(&l[2], "2026-12-10", "KXFED-26DEC-T4.25: Yes", 5.18, 10.0, Some(1.67));
        assert_eq!((l[0].fee, l[0].game.as_str(), l[2].end), (Some(1.7), "KXNBAGAME-26DEC23CHAORL-CHA", End::Sold(6.85)));
        // A file where every bet ran to the end says “settlement” in every row, and still has a bet in each.
        let t: String = t.lines().filter(|x| !x.starts_with("trade")).map(|x| format!("{x}\n")).collect();
        assert_eq!(all(&t), l[..2]);
        // A tracker, with the winnings in one column and the moments in another.
        let t = "bet_id,sportsbook,type,status,odds,closing_line,ev,amount,profit,time_placed_iso,time_settled_iso,bet_info,sports,leagues\nabc123456,Book,straight,SETTLED_WIN,1.909,1.87,0.02,22,20,2026-11-01T17:00:00Z,2026-11-01T20:30:00Z,Bills -3.5,Football,NFL\nabc123457,Book,straight,lost,2.5,2.4,0.02,10,-10,2026-11-01T17:00:00Z,2026-11-01T20:30:00Z,Jets,Football,NFL\n";
        let l = go(t, &Opts::default());
        is(l[0].as_ref().unwrap(), "2026-11-1", "Bills -3.5", 22.0, 42.0, Some(20.0));
        is(l[1].as_ref().unwrap(), "2026-11-1", "Jets", 10.0, 25.0, Some(-10.0));
    }
    #[test]
    fn a_row_for_buying_and_another_for_what_came_back() {
        // The way a big exchange writes it, newest first: bought twice and paid, sold early, half sold, lost and never paid, and money that isn't a bet.
        let t = "\"marketName\",\"action\",\"usdcAmount\",\"tokenAmount\",\"tokenName\",\"timestamp\",\"hash\"\n\
            \"\",\"Maker Rebate\",\"0.12\",\"0\",\"\",\"1798200000\",\"0xaa00000009\"\n\
            \"Hornets vs. Magic\",\"Redeem\",\"150\",\"150\",\"\",\"1798100000\",\"0xaa00000008\"\n\
            \"Will it snow in Boston?\",\"Sell\",\"12.5\",\"50\",\"Yes\",\"1798090000\",\"0xaa00000007\"\n\
            \"Suns vs. Kings\",\"Sell\",\"70\",\"100\",\"Suns\",\"1798080000\",\"0xaa00000006\"\n\
            \"Suns vs. Kings\",\"Buy\",\"58\",\"100\",\"Suns\",\"1798075000\",\"0xaa00000005\"\n\
            \"Hornets vs. Magic\",\"Buy\",\"21\",\"50\",\"Hornets\",\"1798074000\",\"0xaa00000004\"\n\
            \"Hornets vs. Magic\",\"Buy\",\"41\",\"100\",\"Hornets\",\"1798073000\",\"0xaa00000003\"\n\
            \"Will it snow in Boston?\",\"Buy\",\"20\",\"100\",\"Yes\",\"1798072000\",\"0xaa00000002\"\n\
            \"Heat vs. Bulls\",\"Buy\",\"30\",\"60\",\"Bulls\",\"1797900000\",\"0xaa00000001\"\n\
            \"\",\"Deposit\",\"200\",\"0\",\"\",\"1797800000\",\"0xaa00000000\"\n";
        let bets = |t: &str, o: &Opts| { let (r, s) = rows(&open(t.as_bytes()).unwrap(), o, TODAY); (r.into_iter().enumerate().filter(|x| !s.with.contains(&x.0)).map(|x| x.1.map(|r| sum(&r)).map_err(|e| e[..e.len().min(26)].to_string())).collect::<Vec<_>>(), s.with.len(), s.alone) };
        let b = |day: &str, name: &str, cost, pays, made| Ok((day.to_string(), name.to_string(), cost, pays, made));
        assert_eq!(bets(t, &Opts::default()), (vec![b("2026-12-23", "Suns", 58.0, 100.0, Some(12.0)), b("2026-12-23", "Hornets", 62.0, 150.0, Some(88.0)), Err("You sold 50 of 100 shares,".into()), b("2026-12-21", "Bulls", 30.0, 60.0, None)], 6, 1));
        // They say that what never came back is lost.
        assert_eq!(bets(t, &Opts { lost: true, ..Opts::default() }).0[2..], [b("2026-12-23", "Yes", 20.0, 100.0, Some(-7.5)), b("2026-12-21", "Bulls", 30.0, 60.0, Some(-30.0))]);
        // The oldest first, with a fee each way: another place, and the same rules.
        let t = "Activity Date\tDescription\tTrans Code\tQuantity\tPrice\tAmount\tFee\n12/3/2026\tLakers\tBTO\t100\t$0.60\t($60.00)\t$1.00\n12/3/2026\tLakers\tSTC\t100\t$0.75\t$75.00\t$1.00\n12/4/2026\tCeltics\tSTC\t10\t$0.75\t$7.50\t\n12/5/2026\tJazz\tSplit\t10\t\t$5.00\t\n";
        assert_eq!(bets(t, &Opts::default()), (vec![b("2026-12-3", "Lakers", 61.0, 100.0, Some(13.0)), Err("This is what came back fro".into()), Err("We don’t know what this ".into())], 1, 0));
        // What pays $1 or nothing at the end, and one whose end can't be read: that one isn't offered as lost.
        let t = "Market,Outcome,Action,Shares,Price,Fee,Date\nHornets at Magic,Hornets,Buy,100,$0.41,$1.68,2026-12-20\nHornets at Magic,Hornets,Sell,40,$0.60,$0.67,2026-12-20\nHornets at Magic,Hornets,Sell,60,$0.70,$0.88,2026-12-20\nBulls at Heat,Bulls,Buy,50,$0.30,$0.74,2026-12-21\nBulls at Heat,Bulls,Settlement,50,$1.00,$0,2026-12-22\nSuns at Kings,Suns,Buy,20,$0.55,$0.35,2026-12-22\nSuns at Kings,Suns,Settlement,20,$0.00,$0,2026-12-23\nJazz at Nets,Jazz,Buy,10,$0.50,$0.10,2026-12-23\nJazz at Nets,Jazz,Settlement,,,,2026-12-24\n";
        assert_eq!(bets(t, &Opts { lost: true, ..Opts::default() }), (vec![b("2026-12-20", "Hornets", 42.68, 100.0, Some(21.77)), b("2026-12-21", "Bulls", 15.74, 50.0, Some(34.26)), b("2026-12-22", "Suns", 11.35, 20.0, Some(-11.35)), Err("Something came back from t".into()), Err("This row doesn’t say how".into())], 4, 0));
        // A list that only says “Buy” has a bet in each row, and its results are its own.
        assert_eq!(bets("Side,Bet,Price,Shares,Result\nBuy,Lakers,60¢,100,W\nBuy,Lakers,60¢,50,L\n", &Opts::default()), (vec![b("", "Lakers", 60.0, 100.0, Some(40.0)), b("", "Lakers", 30.0, 50.0, Some(-30.0))], 0, 0));
    }
    #[test]
    fn numbers_from_other_places() {
        let n = |s, sep| number(s, sep).map(|n| n.v);
        assert_eq!((n("12,50", Sep::Comma), n("1.250,50", Sep::Comma), n("1.250", Sep::Comma), n("1,250", Sep::Dot), n("$1,250.50", Sep::Dot), n("(50.00)", Sep::Dot), n("−$50", Sep::Dot), n("1.5k", Sep::Dot), n("1 250", Sep::Dot)), (Ok(12.5), Ok(1250.5), Ok(1250.0), Ok(1250.0), Ok(1250.5), Ok(-50.0), Ok(-50.0), Ok(1500.0), Ok(1250.0)));
        assert_eq!((n("1,250", Sep::Both), n("=A1*2", Sep::Dot), n("€50", Sep::Dot), n("1,2,3", Sep::Dot), n("12a", Sep::Dot), n("1.2.3", Sep::Dot), n(".41", Sep::Dot), n("0.125", Sep::Comma)), (Err(Bad::Which), Err(Bad::Formula), Err(Bad::Foreign), Err(Bad::Not), Err(Bad::Not), Err(Bad::Not), Ok(0.41), Ok(0.125)));
        // Semicolons and commas, days first: a spreadsheet from another country.
        let l = all("Date;Bet;Odds;Stake;Result;Payout\n23/12/2026;Lakers;1,91;12,50;W;23,88\n3/12/2026;Celtics;2,10;1.250,50;L;0\n");
        is(&l[0], "2026-12-23", "Lakers", 12.5, 23.88, Some(11.38));
        is(&l[1], "2026-12-3", "Celtics", 1250.5, 2626.05, Some(-1250.5));
        // A comma that wasn't in quotes makes a cell too many, and then nothing fits.
        assert!(go("Date,Bet,Odds,Stake,Result\n12/3/2026,Lakers,1,91,50,W\n", &Opts::default())[0].is_err());
    }
    #[test]
    fn every_way_to_write_a_price() {
        let p = |s: &str| match price(s, Sep::Dot) { Ok(Price::Sure(p)) => (p * 1000.0).round() / 1000.0, Ok(Price::Bare(x)) => x, Err(_) => -1.0 };
        assert_eq!([p("41¢"), p("41c"), p("0.41"), p(".41"), p("$0.41"), p("-150"), p("−150"), p("+120"), p("EVEN"), p("41 cents"), p("41%"), p("1.91"), p("+50"), p("$41"), p("0"), p("abc"), p("0.41c")], [0.41, 0.41, 0.41, 0.41, 0.41, 0.6, 0.6, 0.455, 0.5, 0.41, 0.41, 1.91, -1.0, -1.0, -1.0, -1.0, 0.004]);
        // The column decides what a number alone is, and when it can't, nobody guesses.
        let each = |t: &str| go(t, &Opts::default()).into_iter().map(|r| r.map(|r| (r.price * 1000.0).round() / 1000.0).ok()).collect::<Vec<_>>();
        assert_eq!(each("Bet,Price,Shares,Result\nA,41,10,W\nB,62,10,L\nC,8,10,L\n"), [Some(0.41), Some(0.62), Some(0.08)]);
        assert_eq!(each("Bet,Odds,Stake,Result\nA,-110,10,W\nB,120,10,L\n"), [Some(0.524), Some(0.455)]);
        assert_eq!(each("Bet,Odds,Stake,Result\nA,1.91,10,W\nB,3,10,L\n"), [Some(0.524), Some(0.333)]);
        assert_eq!(each("Bet,Odds,Stake,Result\nA,2,10,W\nB,3,10,L\n"), [None, None]);
    }
    #[test]
    fn days_are_read_the_american_way_unless_they_cant_be() {
        let d = |t: &str| go(t, &Opts::default()).into_iter().map(|r| r.map(|r| sum(&r).0).unwrap_or_else(|e| e)).collect::<Vec<_>>();
        assert_eq!(d("3/12 A -110 $10 W"), ["2026-3-12"]);
        assert_eq!(d("25/12 A -110 $10 W\n3/12 B -110 $10 W"), ["2026-12-25", "2026-12-3"]);
        assert_eq!(rows(&open(b"3/12 A -110 $10 W").unwrap(), &Opts { first: Some(true), ..Opts::default() }, TODAY).0[0].as_ref().unwrap().day, date(2026, 12, 3));
        // 11/30 can only be November, 25/12 can only be December, and 3/4 can be either.
        let l = d("11/30 A -110 $10 W\n25/12 B -110 $10 W\n3/4 C -110 $10 W");
        assert!(l[0] == "2026-11-30" && l[1] == "2026-12-25" && l[2].contains("which one 3/4 is"), "{l:?}");
        assert_eq!([day("Dec 3rd"), day("Wed, Dec 3, 2025"), day("3 December 2025")].map(|x| x.and_then(|x| x.on(false, TODAY)).map(time::civil)), [Some((2026, 12, 3)), Some((2025, 12, 3)), Some((2025, 12, 3))]);
        assert_eq!([day("2026-12-24T03:10:00Z"), day("2026-12-24 03:10:00 UTC"), day("1798080600"), day("1798080600000"), day("46379"), day("20261223"), day("2026-12-23")].map(|x| x.and_then(|x| x.on(false, TODAY)).map(time::civil)), [Some((2026, 12, 23)); 7]);
        assert_eq!([day("2/30/2026"), day("13/13/2026"), day("99999"), day("Lakers")].map(|x| x.and_then(|x| x.on(false, TODAY))), [None; 4]);
        // Still open, it can be tomorrow. Over, it can't.
        assert_eq!(d("12/28 A -110 $10"), ["2026-12-28"]);
        assert!(why("Date,Bet,Odds,Stake,Result\n3/4/2027,A,-110,10,W\n").contains("hasn’t come yet"));
    }
    #[test]
    fn what_doesnt_add_up_is_said_and_not_fixed() {
        for (t, w) in [("Date,Bet,Odds,Stake,Result,Payout\n12/3/2026,A,-150,50,W,0\n", "nothing came back"), ("Date,Bet,Odds,Stake,Result,Payout\n12/3/2026,A,-150,50,W,120\n", "$83.33 comes back"), ("Date,Bet,Odds,Stake,Result,Payout\n12/3/2026,A,-150,50,L,20\n", "it lost, and that $20"),
            ("Bet,Odds,Stake,Result\nLakers,,50,L\n", "no price"), ("Bet,Odds,Stake,Result\nLakers,-150,,L\n", "how much you put in"), ("Bet,Odds,Stake,Result\nLakers,-150,=B2*2,L\n", "formula"), ("Bet,Odds,Stake,Result\nLakers,-150,€50,L\n", "only counts dollars"), ("Bet,Odds,Stake,Result\nLakers,-150,50,maybe\n", "how it ended"), ("Bet,Odds,Stake,Result\nLakers,-150,50,cashed out\n", "for how much"),
            ("Bet,Price,Shares,Cost,Result\nLakers,41¢,100,80,L\n", "100 shares at 41¢ are $41"), ("Bet,Odds,Stake,Result\nLakers,-150,2000000,L\n", "$1,000,000"), ("Date,Bet,Odds,Stake,Result\nyesterday,Lakers,-150,50,L\n", "read this day"), ("Bet,Odds,Stake,Result\n,-150,50,L\n", "no team or question")] { let e = why(t); assert!(e.contains(w), "{e}\n{t}") }
        // What it calls a payout can be only the winnings, and the rows say so by themselves.
        let l = all("Bet,Odds,Stake,Result,Payout\nA,-150,50,W,33.33\nB,+120,10,W,12\nC,-110,11,L,0\n");
        assert_eq!(l.iter().map(|r| cent(r.made().unwrap())).collect::<Vec<_>>(), [33.33, 12.0, -11.0]);
        // The fee can be inside the cost, and then the numbers show it.
        let r = one("Bet,Price,Shares,Cost,Result\nHornets,41¢,100,42.68,W\n");
        assert_eq!((r.cost, r.fee, r.made().map(cent)), (42.68, Some(1.68), Some(57.32)));
        let l = all("Bet,Price,Shares,Cost,Fee,Result\nHornets,41¢,100,42.68,1.68,W\nMagic,41¢,100,41,1.68,W\n");
        assert_eq!((l[0].cost, l[1].cost), (42.68, 42.68));
    }
    #[test]
    fn files_that_arent_lists_say_what_they_are() {
        for (b, w) in [(&b"\x89PNG\r\n\x1a\n...."[..], "picture"), (b"\xff\xd8\xff\xe0", "picture"), (b"PK\x03\x04....", "spreadsheet file"), (b"%PDF-1.7", "PDF"), (b"  \n ", "nothing in it"), (b"<html><body><p>Hi</p></body></html>", "web page"), (b"\x00\x01\x02\x03\x04\x05abc", "isn’t text"), (b"Date,Bet,Odds,Stake,Result\n", "no bets under it")] { let e = open(b).expect_err(w); assert!(e.contains(w), "{e}") }
        assert!(open(&vec![b'a'; SIZE + 1]).is_err());
        // Excel on Windows, and Excel's other text.
        let r = rows(&open(b"Bet,Price,Shares,Result\nHornets,41\xa2,100,W\n").unwrap(), &Opts::default(), TODAY).0.remove(0).unwrap();
        assert_eq!(r.cost, 41.0);
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain("Bet\tPrice\tShares\tResult\nHornets\t41¢\t100\tW\n".encode_utf16().flat_map(|x| x.to_le_bytes())).collect();
        assert_eq!(rows(&open(&wide).unwrap(), &Opts::default(), TODAY).0.remove(0).unwrap().cost, 41.0);
        // A page with a table in it.
        let r = one("<!doctype html><table><tr><th>Bet</th><th>Odds</th><th>Stake</th><th>Result</th></tr><tr><td><b>Lakers</b></td><td>&minus;150</td><td>$50</td><td>W</td></tr></table>");
        is(&r, "", "Lakers", 50.0, 83.33, Some(33.33));
    }
    #[test]
    fn nasty_lists_never_break_it() {
        // Quotes that never close, a formula for a name, other alphabets, and a cell with a new line in it.
        let l = go("Bet,Odds,Stake,Result\n\"Lakers,-150,50,W\nCeltics,-150,50,W\n=HYPERLINK(1),-150,50,L\n東京ジャイアンツ,-150,50,L\n\"Two\nlines\",-150,50,L\n<script>alert(1)</script>,-150,50,L\n", &Opts::default());
        assert_eq!(l.iter().map(|r| r.as_ref().map(|r| r.name().to_string()).unwrap_or_else(|_| "?".into())).collect::<Vec<_>>(), ["\"Lakers", "Celtics", "=HYPERLINK(1)", "東京ジャイアンツ", "Two lines", "<script>alert(1)</script>"]);
        for t in ["\"".repeat(200_000), ",".repeat(200_000), "\t\n".repeat(50_000), "a".repeat(500_000), "<tr".repeat(100_000), "-".repeat(1000), "1/".repeat(1000), "$".repeat(1000), "٣٤٥ ¢ 🏀🏀 W".into(), "NaN inf -inf 1e999 $1e5 W".into(), "0/0 Lakers -100 $0 W".into(), "W".into(), "@ @ @".into(), "12/ /12 13/45 $- +".into()] { if let Ok(l) = open(t.as_bytes()) { let _ = rows(&l, &Opts::default(), TODAY); } }
        // Bits of real rows, cut anywhere and glued back in any order.
        let bits = ["12/3", "Lakers", "-150", "$50", "W", "41¢", "100", "shares", ",", "\t", "\n", "\"", "=", "cashed out", "at", "vs", "+", "−", ".", "0", "é", "¢", "2u", "to win", "fee", "Dec", "2026-12-23T", "(", ")", "@", ":"];
        let mut dice = crate::results::Dice::new(3);
        for _ in 0..4000 { let t: String = (0..12).map(|_| format!("{}{}", bits[(dice.roll() * bits.len() as f64) as usize], if dice.roll() < 0.7 { " " } else { "" })).collect(); if let Ok(l) = open(t.as_bytes()) { for r in rows(&l, &Opts::default(), TODAY).0.into_iter().flatten() { assert!(r.cost > 0.0 && r.shares > r.cost - 0.011 && r.cost.is_finite() && r.back() >= 0.0, "{t}: {r:?}") } } }
        let t: String = std::iter::once("Date,Bet,Odds,Stake,Result\n".to_string()).chain((0..12_000).map(|i| format!("12/3/2026,Team {i},-110,{},W\n", 10 + i % 50))).collect();
        let at = std::time::Instant::now();
        let l = open(t.as_bytes()).unwrap();
        assert!(l.rows.len() == ROWS && l.more == 2000 && rows(&l, &Opts::default(), TODAY).0.iter().all(Result::is_ok) && at.elapsed().as_secs() < 5, "{:?}", at.elapsed());
    }
    #[test]
    fn the_same_bet_has_the_same_key() {
        let k = |t: &str| one(t).key();
        assert_eq!(k("12/3 Lakers -150 $50 W"), k("Date,Bet,Odds,Stake,Result\n12/3/2026,Lakers,-150,50,\n"));
        assert_eq!(k("12/3 Lakers -150 $50 W"), k("12/3 Lakers ML 60¢ $50 W"));
        assert_ne!(k("12/3 Lakers -150 $50 W"), k("12/4 Lakers -150 $50 W"));
        assert_ne!(k("12/3 Lakers -3.5 -110 $50 W"), k("12/3 Lakers +3.5 -110 $50 W"));
    }
}
