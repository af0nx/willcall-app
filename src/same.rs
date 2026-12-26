//! Which bets are on the same game, when all there is is a name and a day. Ten bets on one game are one game, so two rows must never pass for two.
//! When it can't tell, it says they're the same one: that can only make the answer more careful.
use crate::{bring::{sport, versus}, time};
use std::{collections::HashMap, sync::LazyLock};

/// City, names and letters of every team in the four leagues.
const TEAMS: [(&str, &str); 4] = [
    ("nba", "atlanta:hawks:atl|boston:celtics:bos|brooklyn:nets:bkn|charlotte:hornets:cha|chicago:bulls:chi|cleveland:cavaliers,cavs:cle|dallas:mavericks,mavs:dal|denver:nuggets:den|detroit:pistons:det|golden state:warriors:gsw,gs|houston:rockets:hou|indiana:pacers:ind|la,los angeles:clippers:lac|la,los angeles:lakers:lal|memphis:grizzlies:mem|miami:heat:mia|milwaukee:bucks:mil|minnesota:timberwolves,wolves:min|new orleans:pelicans,pels:nop|new york:knicks:nyk,ny|oklahoma city:thunder:okc|orlando:magic:orl|philadelphia,philly:76ers,sixers:phi|phoenix:suns:phx|portland:trail blazers,blazers:por|sacramento:kings:sac|san antonio:spurs:sas,sa|toronto:raptors:tor|utah:jazz:uta|washington:wizards:was,wsh"),
    ("nfl", "arizona:cardinals:ari|atlanta:falcons:atl|baltimore:ravens:bal|buffalo:bills:buf|carolina:panthers:car|chicago:bears:chi|cincinnati:bengals:cin|cleveland:browns:cle|dallas:cowboys:dal|denver:broncos:den|detroit:lions:det|green bay:packers:gb|houston:texans:hou|indianapolis,indy:colts:ind|jacksonville:jaguars,jags:jax,jac|kansas city:chiefs:kc|las vegas:raiders:lv|la,los angeles:chargers:lac|la,los angeles:rams:lar,la|miami:dolphins:mia|minnesota:vikings:min|new england:patriots,pats:ne|new orleans:saints:no|new york:giants:nyg|new york:jets:nyj|philadelphia,philly:eagles:phi|pittsburgh:steelers:pit|san francisco:49ers,niners:sf|seattle:seahawks:sea|tampa bay:buccaneers,bucs:tb|tennessee:titans:ten|washington:commanders:was,wsh"),
    ("nhl", "anaheim:ducks:ana|boston:bruins:bos|buffalo:sabres:buf|calgary:flames:cgy|carolina:hurricanes,canes:car|chicago:blackhawks:chi|colorado:avalanche,avs:col|columbus:blue jackets:cbj|dallas:stars:dal|detroit:red wings:det|edmonton:oilers:edm|florida:panthers:fla|la,los angeles:kings:lak,la|minnesota:wild:min|montreal:canadiens,habs:mtl|nashville:predators,preds:nsh|new jersey:devils:njd,nj|new york:islanders:nyi|new york:rangers:nyr|ottawa:senators,sens:ott|philadelphia,philly:flyers:phi|pittsburgh:penguins,pens:pit|st louis:blues:stl|san jose:sharks:sjs,sj|seattle:kraken:sea|tampa bay:lightning:tbl,tb|toronto:maple leafs,leafs:tor|vancouver:canucks:van|utah:mammoth:uta|vegas,las vegas:golden knights:vgk|washington:capitals,caps:wsh,was|winnipeg:jets:wpg"),
    ("mlb", "arizona:diamondbacks,dbacks:ari,az|atlanta:braves:atl|baltimore:orioles:bal|boston:red sox:bos|chicago:cubs:chc|chicago:white sox:cws|cincinnati:reds:cin|cleveland:guardians:cle|colorado:rockies:col|detroit:tigers:det|houston:astros:hou|kansas city:royals:kc|la,los angeles:angels:laa|la,los angeles:dodgers:lad|miami:marlins:mia|milwaukee:brewers:mil|minnesota:twins:min|new york:mets:nym|new york:yankees,yanks:nyy|oakland,sacramento:athletics:ath,oak|philadelphia,philly:phillies:phi|pittsburgh:pirates:pit|san diego:padres:sd|san francisco:giants:sf|seattle:mariners:sea|st louis:cardinals,cards:stl|tampa bay:rays:tb|texas:rangers:tex|toronto:blue jays,jays:tor|washington:nationals,nats:wsh,was"),
];
#[derive(Clone, Copy, PartialEq)]
enum By { Name, City, Tag }
/// Every way to say a team, and which ones it can be: the league and the place in its list.
static KNOWN: LazyLock<HashMap<&'static str, Vec<(By, usize, usize)>>> = LazyLock::new(|| {
    let mut m = HashMap::<_, Vec<_>>::new();
    for (l, (_, t)) in TEAMS.iter().enumerate() { for (i, t) in t.split('|').enumerate() { for (by, words) in [By::City, By::Name, By::Tag].into_iter().zip(t.split(':')) { for w in words.split(',') { m.entry(w).or_default().push((by, l, i)) } } } }
    m
});
/// Words that say what kind of bet it is, and nothing about who plays.
const BET: &str = " ml moneyline money line spread to win wins winner the over under o u total totals points pts goals runs score parlay leg legs alt alternate live first second 1st 2nd 3rd 4th half quarter period inning innings full game match match-up series by team yes no draw tie or and in on of for a an ats teaser prop props boost odds pk ev even both teams btts regular season week jan feb mar apr may jun jul aug sep sept oct nov dec january february march april june july august september october november december 1h 2h 1q 2q 3q 4q f5 reg ot will be ";
/// Too many teams are called this for it to say which.
const HERD: &str = " tigers bulldogs wildcats bears eagles panthers cougars huskies lions rams aggies cowboys hawks owls state city united fc sc st university college women men w ";
fn words(s: &str) -> Vec<String> { s.to_lowercase().replace(['’', '\''], "").replace("st. ", "st ").split(|c: char| !(c.is_alphanumeric() || c == '&')).filter(|w| !w.is_empty()).map(Into::into).collect() }
fn telling(w: &str) -> bool { !BET.contains(&format!(" {w} ")) && !w.chars().all(|c| c.is_ascii_digit()) && !(w.starts_with(['o', 'u']) && w[1..].chars().all(|c| c.is_ascii_digit())) }
/// Who a piece of text is about: teams we know by league and place, or else a word or two of the name.
/// Both, when it's called like a team we know and more than that: the Duke Blue Devils aren't New Jersey's. `pro`: it can be one of those teams.
fn who(s: &str, league: Option<usize>, pro: bool) -> (Vec<(usize, usize)>, Vec<String>) {
    let w = words(s);
    let (mut names, mut cities, mut more, mut i) = (vec![], vec![], false, 0);
    while i < w.len() {
        let found = (1..=2).rev().filter(|n| i + n <= w.len()).find_map(|n| KNOWN.get(w[i..i + n].join(" ").as_str()).map(|l| (n, l))).filter(|_| pro);
        let Some((n, l)) = found else { more |= telling(&w[i]) && w[i].chars().count() > 1 && sport(&w[i]).is_none(); i += 1; continue };
        for (by, a, b) in l.iter().filter(|x| league.is_none_or(|k| k == x.1)) {
            // Letters count when they're written as letters: LAL, and never “no” or “min”.
            match by { By::Name => names.push((*a, *b)), By::City => { let one = w.get(i + n).filter(|x| x.chars().count() == 1); if one.is_none_or(|c| TEAMS[*a].1.split('|').nth(*b).and_then(|t| t.split(':').nth(1)).is_some_and(|t| t.starts_with(c.as_str()))) { cities.push((*a, *b)) } } By::Tag => if s.split(|c: char| !c.is_alphanumeric()).any(|x| x.len() > 1 && x != "NO" && x.to_lowercase() == w[i] && x.chars().all(|c| c.is_ascii_uppercase())) && (w[i].len() > 2 || league.is_some()) { names.push((*a, *b)) } }
        }
        i += n;
    }
    // “New York Giants” is one team, and “Giants” alone could be two.
    let both: Vec<_> = names.iter().filter(|x| cities.contains(x)).copied().collect();
    more &= both.is_empty();
    let mut l = if !both.is_empty() { both } else if !names.is_empty() { names } else { cities };
    l.sort();
    l.dedup();
    if !l.is_empty() && !more { return (l, vec![]) }
    let t: Vec<String> = w.into_iter().filter(|x| telling(x) && sport(x).is_none()).collect();
    let Some(a) = t.first() else { return (l, vec![]) };
    // North Carolina isn't Carolina, and Michigan State isn't Michigan.
    let two = t.len() > 1 && (["north", "south", "east", "west", "northern", "southern", "eastern", "western", "central", "new", "san", "saint", "st", "los", "las", "old", "real", "manchester", "boston", "man", "j", "a", "de", "van"].contains(&a.as_str()) || a.chars().count() == 1 || ["state", "st", "tech", "am", "a&m", "southern", "christian"].contains(&t[1].as_str()));
    let mut o = vec![if two { format!("{a} {}", t[1]) } else { a.clone() }];
    if let Some(z) = t.last().filter(|z| t.len() > 1 && !two && !HERD.contains(&format!(" {z} "))) { o.push(z.clone()) }
    if let Some(z) = t.last().filter(|_| a.chars().count() == 1 && t.len() > 1) { o.push(z.clone()) }
    (l, o)
}
/// An exchange's short name for a market has the day and both teams in it: KXNBAGAME-26DEC23CHAORL-CHA.
fn ticker(s: &str) -> Option<(Option<usize>, Option<i64>, Vec<(usize, usize)>, String)> {
    let p: Vec<&str> = s.trim().split('-').collect();
    if p.len() < 2 || !p[0].starts_with("KX") || !s.trim().chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "-.".contains(c)) { return None }
    let league = TEAMS.iter().position(|t| p[0].contains(&t.0.to_uppercase()) && !p[0].contains("WNBA"));
    let (b, month) = (p[1], |m: &str| ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"].iter().position(|x| *x == m));
    let day = (b.len() >= 7).then(|| Some(time::days(2000 + b[..2].parse::<i64>().ok()?, month(&b[2..5])? as i64 + 1, b[5..7].parse().ok()?))).flatten();
    let pair = b.get(7..).map(|t| t.trim_start_matches(|c: char| c.is_ascii_digit())).unwrap_or("").to_lowercase();
    let teams = league.and_then(|k| { let id = |t: &str| KNOWN.get(t).and_then(|l| l.iter().find(|x| x.0 == By::Tag && x.1 == k)).map(|x| (x.1, x.2)); (2..=4).filter_map(|i| Some(vec![id(pair.get(..i)?)?, id(pair.get(i..)?)?])).next() }).unwrap_or_default();
    // Two markets on one game share the middle, and two answers to one question share all but the end.
    Some((league, day, teams, if day.is_some() && !pair.is_empty() { b.to_string() } else { p[..p.len().min(2)].join("-") }))
}
/// Who a market's short name is about: “Hornets” for KXNBAGAME-26DEC23CHAORL-CHA, the letters it uses for a team we don't know, and all of it when it isn't about a team.
pub fn called(s: &str) -> Option<String> {
    let (league, ..) = ticker(s)?;
    let p: Vec<&str> = s.trim().split('-').collect();
    let end = p.last().copied().filter(|e| p.len() == 3 && !e.is_empty() && e.chars().all(|c| c.is_ascii_uppercase()) && p[1].get(7..).is_some_and(|m| m.contains(e)));
    let Some(end) = end else { return Some(s.trim().into()) };
    let team = KNOWN.get(end.to_lowercase().as_str()).and_then(|l| l.iter().find(|x| x.0 == By::Tag && Some(x.1) == league)).and_then(|x| TEAMS[x.1].1.split('|').nth(x.2)?.split(':').nth(1)?.split(',').next());
    Some(team.map_or_else(|| end.into(), |t| t.split(' ').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ")))
}

/// All we know about one bet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clue<'a> { pub day: Option<i64>, pub game: &'a str, pub pick: &'a str, pub sport: &'a str, /* a name for the game that's surely the same for all its bets */ pub event: &'a str, /* only that name counts */ pub alone: bool }
/// What a bet is on: the game, the market in it, their side, the sport, and if the text says who plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot { pub event: String, pub market: String, pub side: String, pub sport: String, pub named: bool }
/// Yes and no, over and under, and one team against the other: only one of the two can win.
fn market(c: &Clue, team: &str) -> (String, String) {
    let w: Vec<String> = c.pick.to_lowercase().replace('−', "-").split(|c: char| c.is_whitespace() || c == ':' || c == ',').filter(|x| !x.is_empty()).map(Into::into).collect();
    let number = |x: &str| x.trim_start_matches(['+', '-', 'o', 'u']).parse::<f64>().ok();
    if let Some(x) = w.last().filter(|x| ["yes", "no"].contains(&x.as_str())) { return (format!("yes or no, {} {}", words(c.game).join(" "), words(c.pick).iter().filter(|x| !["yes", "no"].contains(&x.as_str())).cloned().collect::<Vec<_>>().join(" ")), x.clone()) }
    let total = w.iter().enumerate().find_map(|(i, x)| if ["over", "under", "o", "u"].contains(&x.as_str()) { Some((x.chars().next()?, w.get(i + 1).and_then(|x| number(x))?)) } else if x.starts_with(['o', 'u']) && x.len() > 1 { Some((x.chars().next()?, number(x)?)) } else { None });
    if let Some((side, n)) = total { return (format!("total {n}"), side.to_string()) }
    if team.is_empty() { return Default::default() }
    match w.iter().find(|x| x.starts_with(['+', '-']) && number(x).is_some_and(|n| n < 100.0)) { Some(x) => (format!("spread {}", number(x).unwrap_or(0.0)), team.into()), None if w.iter().any(|x| number(x).is_some()) => Default::default(), None => ("winner".into(), team.into()) }
}
/// Bets that share a day and a name are on one game, and so is whoever shares one with them.
pub fn spots(l: &[Clue]) -> Vec<Spot> {
    fn root(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i] } i }
    let (mut up, mut seen, mut out): (Vec<usize>, HashMap<String, usize>, Vec<Spot>) = ((0..l.len()).collect(), HashMap::new(), vec![]);
    for (i, c) in l.iter().enumerate() {
        let mut keys = if c.event.is_empty() { vec![] } else { vec![format!("e {}", c.event)] };
        let mut spot = Spot { sport: c.sport.into(), ..Spot::default() };
        if !c.alone {
            let league = TEAMS.iter().position(|t| t.0 == c.sport);
            let pro = league.is_some() || ["", "Football", "Basketball"].contains(&c.sport);
            // “NBA: Hornets at Magic” says the league as well.
            let league = league.or_else(|| words(c.game).iter().chain(&words(c.pick)).find_map(|w| TEAMS.iter().position(|t| t.0 == w)));
            let tick = ticker(c.game).or_else(|| ticker(c.pick));
            let (mut teams, mut names) = (vec![], vec![]);
            let (mut day, mut both) = (c.day, false);
            let pick = who(c.pick, league, pro);
            if let Some((k, d, t, all)) = &tick { keys.push(format!("t {all}")); day = d.or(day); both = t.len() == 2; teams = t.clone(); if spot.sport.is_empty() { spot.sport = k.map_or(String::new(), |k| TEAMS[k].0.into()) } }
            else if let Some((a, b)) = versus(c.game).or_else(|| versus(c.pick)) { let (a, b) = (who(a, league, pro), who(b, league, pro)); both = a.0.len() == 1 && b.0.len() == 1 || !a.1.is_empty() && !b.1.is_empty();
                // The one we're sure of says which league the other plays in.
                let k = match (a.0.as_slice(), b.0.as_slice()) { ([x], _) | (_, [x]) => Some(x.0), _ => None };
                teams = a.0.into_iter().chain(b.0).filter(|x| k.is_none_or(|k| k == x.0)).collect(); names = a.1.into_iter().chain(b.1).collect() }
            else { let g = who(c.game, league, pro); let asks = c.game.trim_end().ends_with('?') || ["yes", "no"].contains(&c.pick.trim().to_lowercase().as_str()) || c.game.to_lowercase().starts_with("will ");
                // A question is one thing to be right about, whatever day they bought it.
                if asks && (g.0.is_empty() || !g.1.is_empty()) { let t = words(c.game).into_iter().filter(|w| telling(w)).collect::<Vec<_>>().join(" "); if !t.is_empty() { keys.push(format!("q {t}")) } }
                if !pick.0.is_empty() || g.0.is_empty() && !pick.1.is_empty() { (teams, names) = pick.clone() } else if !asks || !g.0.is_empty() { (teams, names) = g } }
            let mut k: Vec<usize> = teams.iter().map(|x| x.0).collect();
            k.dedup();
            if let (true, true, [k]) = (spot.sport.is_empty(), names.is_empty(), k.as_slice()) { spot.sport = TEAMS[*k].0.into() }
            // Football is played once a week, and people bet on it all week long.
            let slot = |d: i64| if ["nfl", "cfb", "Football"].contains(&spot.sport.as_str()) { format!("w{}", (d + 2).div_euclid(7)) } else { d.to_string() };
            let at = day.map_or("?".into(), slot);
            spot.named = !teams.is_empty() || !names.is_empty() || !keys.is_empty();
            for (a, b) in &teams { keys.push(format!("{at} {a}.{b}")) }
            for n in &names { keys.push(format!("{at} {n}")) }
            // The night before and the day of the game are two dates for one game. In baseball they're two games.
            if let (true, Some(d)) = (both && spot.sport != "mlb", day) { let mut p: Vec<String> = teams.iter().map(|x| format!("{}.{}", x.0, x.1)).chain(names.iter().cloned()).collect(); p.sort(); for d in [d, d - 1] { keys.push(format!("{} both {}", slot(d), p.join(" "))) } }
            // Nobody says who played. All of those from one day could be the same game.
            if keys.is_empty() { keys.push(format!("{at} nobody")) }
            let side = match (&pick.0[..], &pick.1[..]) { ([x, ..], _) => format!("{}.{}", x.0, x.1), (_, [n, ..]) => n.clone(), _ => String::new() };
            (spot.market, spot.side) = market(c, &side);
        }
        for k in keys { match seen.get(&k) { Some(j) => { let (a, b) = (root(&mut up, *j), root(&mut up, i)); up[a.max(b)] = a.min(b) } None => { seen.insert(k, i); } } }
        out.push(spot);
    }
    // A name every version of the notebook knows goes first, so what was there before looks the same.
    let mut names = HashMap::<usize, String>::new();
    for (i, c) in l.iter().enumerate().filter(|x| !x.1.event.is_empty()) { let r = root(&mut up, i); names.entry(r).or_insert_with(|| c.event.into()); }
    for (i, s) in out.iter_mut().enumerate() { let r = root(&mut up, i); s.event = names.get(&r).cloned().unwrap_or_else(|| format!("list:{r}")) }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c<'a>(day: i64, game: &'a str, pick: &'a str, sport: &'a str) -> Clue<'a> { Clue { day: (day > 0).then_some(day), game, pick, sport, ..Clue::default() } }
    /// The same letter for the same game.
    fn say(l: &[Clue]) -> String { let mut m = HashMap::new(); spots(l).iter().map(|s| { let n = m.len() as u8; (b'a' + *m.entry(s.event.clone()).or_insert(n)) as char }).collect() }
    #[test]
    fn a_name_and_a_day_are_enough() {
        // December 23 is day 20,810.
        let d = 20_810;
        assert_eq!(say(&[c(d, "", "Lakers", ""), c(d, "", "LA Lakers ML", "nba"), c(d, "Lakers at Celtics", "Celtics +3.5", ""), c(d, "Boston vs. Los Angeles L", "Over 220.5", "nba"), c(d, "", "BOS -3.5", "nba"), c(d + 2, "", "Lakers", ""), c(d, "", "Hornets", "")]), "aaaaabc");
        // A ticker has all of it inside.
        assert_eq!(say(&[c(d + 1, "KXNBAGAME-26DEC23CHAORL-CHA", "Yes", ""), c(d, "KXNBASPREAD-26DEC23CHAORL-ORL4", "No", ""), c(d, "", "Hornets", ""), c(d, "Orlando at Charlotte", "Magic", ""), c(d, "KXFED-26DEC-T4.25", "Yes", ""), c(d, "KXFED-26DEC-T4.50", "No", "")]), "aaaabb");
        // The night before is the same game, except in baseball.
        assert_eq!((say(&[c(d, "Hornets at Magic", "Hornets", ""), c(d - 1, "Hornets at Magic", "Magic", "")]), say(&[c(d, "Mets at Braves", "Mets", ""), c(d - 1, "Mets at Braves", "Mets", "")])), ("aa".into(), "ab".into()));
        // Football is once a week. December 22 is a Tuesday.
        assert_eq!(say(&[c(d - 1, "", "Bills", ""), c(d + 5, "", "Bills -3", ""), c(d + 6, "", "Bills", ""), c(d - 2, "", "Bills", "")]), "aabc");
        // Without a day, one team is one game.
        assert_eq!(say(&[c(0, "", "Hornets", ""), c(0, "", "Hornets", ""), c(0, "", "Magic", "")]), "aab");
    }
    #[test]
    fn a_code_says_who_its_about() {
        let c = |s: &str| called(s).unwrap_or_default();
        assert_eq!([c("KXNBAGAME-26DEC23CHAORL-CHA"), c("KXMLBGAME-26JUL081940BOSCWS-CWS"), c("KXNCAAMBGAME-26DEC23DUKEUNC-DUKE"), c("KXFED-26DEC-T4.25"), c("KXNBAGAME-26DEC23PORLAL-POR"), c("Lakers"), c("Kansas-City")], ["Hornets", "White Sox", "DUKE", "KXFED-26DEC-T4.25", "Trail Blazers", "", ""].map(String::from));
    }
    #[test]
    fn names_we_dont_know_are_compared_by_their_words() {
        let d = 20_810;
        assert_eq!(say(&[c(d, "", "Duke -3.5", "cbb"), c(d, "Duke Blue Devils at North Carolina", "UNC", ""), c(d, "", "North Carolina ML", ""), c(d, "", "North Dakota", ""), c(d, "", "Michigan", ""), c(d, "", "Michigan State -4", "")]), "aaabcd");
        assert_eq!(say(&[c(d, "Jannik Sinner vs Carlos Alcaraz", "Sinner", "tennis"), c(d, "", "J. Sinner", "tennis"), c(d, "", "Alcaraz", ""), c(d, "", "東京ジャイアンツ", ""), c(d, "", "東京ジャイアンツ ML", "")]), "aaabb");
        // The same question on two days is one question, and bets that don't say who played are one game a day.
        assert_eq!(say(&[c(d, "Will it snow in Boston?", "Yes", ""), c(d - 9, "Will it snow in Boston?", "No", ""), c(d, "", "Over 220.5", ""), c(d, "", "3-leg parlay", ""), c(d + 1, "", "Under 7.5", "")]), "aabbc");
        // Giants could be two teams, and the city says which.
        assert_eq!(say(&[c(d, "", "New York Giants", ""), c(d, "", "San Francisco Giants", ""), c(d, "", "NYG", "")]), "aba");
    }
    #[test]
    fn what_was_in_the_notebook_keeps_its_name() {
        let d = 20_810;
        let l = spots(&[c(d, "", "Hornets", ""), Clue { event: "g1", ..c(d, "Hornets at Magic", "Hornets", "nba") }, Clue { event: "hand:x", alone: true, ..Clue::default() }, Clue { event: "hand:x", alone: true, ..Clue::default() }]);
        assert_eq!(l.iter().map(|s| s.event.as_str()).collect::<Vec<_>>(), ["g1", "g1", "hand:x", "hand:x"]);
        assert!(l[0].sport == "nba" && l[0].named);
    }
    #[test]
    fn only_one_side_can_win() {
        let d = 20_810;
        let m = |a: Clue, b: Clue| { let l = spots(&[a, b]); (l[0].market == l[1].market && !l[0].market.is_empty(), l[0].side == l[1].side) };
        assert_eq!(m(c(d, "", "Lakers ML", ""), c(d, "Lakers at Celtics", "Boston", "")), (true, false));
        assert_eq!(m(c(d, "", "Lakers", ""), c(d, "", "LA Lakers ML", "")), (true, true));
        assert_eq!(m(c(d, "", "Over 220.5", ""), c(d, "", "u220.5", "")), (true, false));
        assert_eq!(m(c(d, "", "Lakers -3.5", ""), c(d, "", "Celtics +3.5", "")), (true, false));
        assert_eq!(m(c(d, "", "Lakers -3.5", ""), c(d, "", "Lakers", "")).0, false);
        assert_eq!(m(c(d, "Will it snow?", "Yes", ""), c(d, "Will it snow?", "No", "")), (true, false));
    }
    #[test]
    fn ten_thousand_bets_take_a_moment() {
        let t: Vec<String> = (0..10_000).map(|i| format!("Team{} at Side{}", i % 700, i % 900)).collect();
        let at = std::time::Instant::now();
        assert!(spots(&t.iter().enumerate().map(|(i, t)| c(20_000 + i as i64 % 800, t, "Over 7.5", "")).collect::<Vec<_>>()).len() == 10_000 && at.elapsed().as_secs() < 5);
    }
}
