//! Ranking for Start and Alt+Tab: accent-blind, forgiving, and fast enough to run on every key.

pub fn fold(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'ą' | 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'ć' | 'ç' | 'č' => 'c',
        'ę' | 'é' | 'è' | 'ê' | 'ë' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ł' => 'l',
        'ń' | 'ñ' | 'ň' => 'n',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
        'ś' | 'š' | 'ß' => 's',
        'ú' | 'ù' | 'û' | 'ü' | 'ů' => 'u',
        'ź' | 'ż' | 'ž' => 'z',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// App names are folded once when the installed app list changes.
pub struct Name {
    low: Box<[char]>,
    starts: Box<[bool]>,
}

impl Name {
    pub fn new(name: &str) -> Self {
        let mut low = Vec::with_capacity(name.len());
        let mut starts = Vec::with_capacity(name.len());
        let mut previous = ' ';
        let mut folded = ' ';
        for c in name.chars() {
            let f = fold(c);
            starts.push(!folded.is_alphanumeric() || (c.is_uppercase() && previous.is_lowercase())
                || (f.is_ascii_digit() && !folded.is_ascii_digit()));
            low.push(f);
            previous = c;
            folded = f;
        }
        Self { low: low.into_boxed_slice(), starts: starts.into_boxed_slice() }
    }
}

/// Prepare the typed words once, regardless of the number of candidates.
pub struct Query(Vec<Vec<char>>);

impl Query {
    pub fn new(query: &str) -> Self {
        Self(query.split_whitespace().map(|word| word.chars().map(fold).collect()).collect())
    }

    pub fn score(&self, name: &Name) -> Option<i32> {
        if self.0.is_empty() { return None; }
        let mut total = 0;
        for q in &self.0 {
            total += match q.as_slice() {
                [c] => letter_score(*c, name)?,
                _ => word_score(q, &name.low, &|i| name.starts[i])?,
            };
        }
        Some(total - name.low.len() as i32 / 4)
    }

    pub fn text(&self, name: &str) -> Option<i32> {
        self.score(&Name::new(name))
    }
}

/// Higher is better; every query word must match somewhere.
pub fn score(query: &str, name: &str) -> Option<i32> {
    Query::new(query).text(name)
}

// The first key only needs the earliest match, unless a later word starts with it.
fn letter_score(c: char, name: &Name) -> Option<i32> {
    let mut first = None;
    for (i, &ch) in name.low.iter().enumerate() {
        if ch != c { continue; }
        if i == 0 { return Some(if name.low.len() == 1 { 1004 } else { 804 }); }
        if name.starts[i] { return Some(604); }
        first.get_or_insert(i);
    }
    first.map(|i| 304 - i.min(40) as i32)
}

fn word_score(q: &[char], low: &[char], start: impl Fn(usize) -> bool) -> Option<i32> {
    let n = q.len();
    if n > low.len() {
        return None;
    }
    let mut best: Option<i32> = None;
    for i in 0..=low.len() - n {
        if low[i..i + n] == *q {
            let s = if i == 0 && n == low.len() {
                1000
            } else if i == 0 {
                800
            } else if start(i) {
                600
            } else {
                300 - i.min(40) as i32
            };
            if s >= 600 { return Some(s + n as i32 * 4); }
            best = best.max(Some(s + n as i32 * 4));
        }
    }
    if best.is_some() {
        return best;
    }
    // Initials: "vsc" finds Visual Studio Code.
    if n >= 2 && (0..low.len()).filter(|&i| start(i) && low[i].is_alphanumeric()).map(|i| low[i]).take(n).eq(q.iter().copied()) {
        return Some(500 + n as i32 * 4);
    }
    // Letters in order, starting at a word, without big holes.
    if n < 3 {
        return None;
    }
    (0..low.len())
        .filter(|&i| low[i] == q[0] && start(i))
        .filter_map(|s| {
            let (mut at, mut gaps) = (s, 0i32);
            for &c in &q[1..] {
                let next = low[at + 1..].iter().position(|&x| x == c)?;
                gaps += next as i32;
                at += next + 1;
            }
            (gaps <= n as i32).then_some(200 - gaps * 15)
        })
        .max()
}

/// `yt lofi` and friends. Returns the label and the address.
pub fn shortcut(query: &str) -> Option<(&'static str, String)> {
    let (key, rest) = query.trim().split_once(' ')?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let (name, base) = match key.to_lowercase().as_str() {
        "yt" => ("YouTube", "https://www.youtube.com/results?search_query="),
        "gh" => ("GitHub", "https://github.com/search?q="),
        "wiki" | "w" => ("Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
        "maps" => ("Google Maps", "https://www.google.com/maps/search/"),
        "so" => ("Stack Overflow", "https://stackoverflow.com/search?q="),
        "crates" => ("crates.io", "https://crates.io/search?q="),
        _ => return None,
    };
    Some((name, format!("{base}{}", encode(rest))))
}

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `example.com/x` typed into search is an address, `file.txt` is not.
pub fn as_url(q: &str) -> Option<String> {
    let q = q.trim();
    if q.contains(char::is_whitespace) {
        return None;
    }
    if q.starts_with("https://") || q.starts_with("http://") {
        return (q.len() > 10).then(|| q.to_string());
    }
    let host = q.split('/').next()?;
    let tld = host.rsplit('.').next()?;
    let known = ["com", "org", "net", "io", "dev", "pl", "eu", "de", "uk", "app", "ai", "gg", "tv", "me", "co", "gov", "edu", "xyz", "rs"];
    (host.contains('.') && !host.starts_with('.') && known.contains(&tld)).then(|| format!("https://{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn best<'a>(q: &str, names: &[&'a str]) -> Option<&'a str> {
        names.iter().filter_map(|n| score(q, n).map(|s| (s, *n))).max_by_key(|x| x.0).map(|x| x.1)
    }
    #[test]
    fn ranks() {
        let apps = ["Visual Studio Code", "Discord", "Disk Cleanup", "Microsoft Edge", "Settings", "Źródło", "Paint 3D", "Notepad++", "Steam"];
        assert_eq!(best("disc", &apps), Some("Discord"));
        assert_eq!(best("vsc", &apps), Some("Visual Studio Code"));
        assert_eq!(best("code", &apps), Some("Visual Studio Code"));
        assert_eq!(best("zrodlo", &apps), Some("Źródło"));
        assert_eq!(best("edge mic", &apps), Some("Microsoft Edge"));
        assert_eq!(best("dscrd", &apps), Some("Discord"));
        assert_eq!(best("qqq", &apps), None);
        assert_eq!(best("", &apps), None);
        assert!(score("steam", "Steam") > score("steam", "Steam Support Center"));
    }
    #[test]
    fn first_letter_matches_general_ranking() {
        for text in ["", "a", "Media App", "App2", "OneDrive", "Źródło", "ß", "中文", "1234567890".repeat(5).as_str()] {
            let name = Name::new(text);
            for c in text.chars().map(fold).chain(['x', '!', 'a']) {
                assert_eq!(letter_score(c, &name), word_score(&[c], &name.low, |i| name.starts[i]));
            }
        }
    }
    #[test]
    fn urls_and_shortcuts() {
        assert_eq!(as_url("github.com/x").as_deref(), Some("https://github.com/x"));
        assert_eq!(as_url("notes.txt"), None);
        assert_eq!(as_url("hello world.com"), None);
        assert_eq!(shortcut("yt lo fi").unwrap().1, "https://www.youtube.com/results?search_query=lo%20fi");
        assert_eq!(encode("zażółć"), "za%C5%BC%C3%B3%C5%82%C4%87");
    }
}
