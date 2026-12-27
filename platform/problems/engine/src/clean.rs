//! What another program or an error says, made fit to go further than the
//! place it was said: into a Problem or its report. A path, an
//! address and an opaque word give way to a word that says what stood
//! there; a line that may name a secret in plain words is no line at all,
//! as nothing says where in it the secret ends.
//!
//! It knows shapes, not secrets: a short one with no name beside it reads
//! as any word. So a caller hands it what Banda itself wrote, and leaves
//! out what it cannot vouch for.

use std::net::{IpAddr, SocketAddr};

/// Words beside which a secret stands in plain sight.
const NAMES: [&str; 12] = [
    "authorization",
    "bearer",
    "cookie",
    "credential",
    "passphrase",
    "passwd",
    "password",
    "private key",
    "secret",
    "token",
    "api key",
    "apikey",
];

/// How the keys of well-known services start, whatever their length.
const KEYS: [&str; 11] = [
    "sk-",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xox",
    "AKIA",
    "ASIA",
];

/// What stands where a path was.
const PATH: &str = "<path>";

/// The longest word with a digit in it that is read as a word.
const WORD: usize = 16;
/// The longest word of letters alone.
const LETTERS: usize = 40;

/// `line` with what it names on this machine and every opaque word taken
/// out; none where it may name a secret in plain words.
pub fn line(line: &str) -> Option<String> {
    let low = line.to_lowercase().replace(['_', '-'], " ");
    if NAMES.iter().any(|name| low.contains(name)) {
        return None;
    }
    // A field's value is a word of its own: `path=/home/ann`. The places go
    // first, as an address and a path may hold what ends one.
    let ends = |c| ends(c) || matches!(c, '=' | ';' | '|' | '[' | ']' | '{' | '}');
    Some(words(&places(line), ends, |word| {
        // An address and a path are said as such, whole.
        place(word).or_else(|| opaque(word).then_some("<id>"))
    }))
}

/// `text` with each path and address in it said as `<path>` and
/// `<address>`, and nothing else changed, but that a path in a quote that
/// is not closed takes the rest of its line with it.
pub fn places(text: &str) -> String {
    words(text, ends, place)
}

/// Whether `c` stands between two words.
fn ends(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\'' | '"' | '`' | '(' | ')' | '<' | '>' | ',')
}

/// `text` with each word between `ends` that `said` has another for said so.
fn words(
    text: &str,
    ends: impl Fn(char) -> bool,
    said: impl Fn(&str) -> Option<&'static str>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let word = &rest[..rest.find(&ends).unwrap_or(rest.len())];
        // What a name is given is a word of its own: `lock=/home/ann`.
        let (name, word) = word.split_at(named(word));
        out.push_str(name);
        rest = &rest[name.len()..];
        let quote = out.chars().last();
        let now = said(word);
        rest = &rest[word.len()..];
        if now == Some(PATH) {
            rest = &rest[goes_on(quote, word, rest)..];
        }
        out.push_str(now.unwrap_or(word));
        if let Some(end) = rest.chars().next() {
            out.push(end);
            rest = &rest[end.len_utf8()..];
        }
    }
    out
}

/// How much of `word` is a name and its `=`: none of an address or a path
/// with one in it.
fn named(word: &str) -> usize {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    match word.split_once('=') {
        Some((name, _)) if name.chars().all(plain) => name.len() + 1,
        _ => 0,
    }
}

/// How much of `rest` is still the path that began with `word`, after
/// `quote`. In a quote, all of it: the spaces in it are the path's own. In
/// none, up to the last word that names a folder in it, as in
/// `/home/ann/my work/x`: a space in its last name is not told from the end
/// of it. It reads no further than the next place, so a text of many paths
/// is read once.
fn goes_on(quote: Option<char>, word: &str, rest: &str) -> usize {
    if let Some(quote @ ('\'' | '"' | '`')) = quote {
        // Some programs close a ` with a '.
        let closes = |c| c == quote || c == '\n' || quote == '`' && c == '\'';
        return rest.find(closes).unwrap_or(rest.len());
    }
    let (mut more, mut at) = (0, 0);
    let mut done = word.ends_with(':');
    for part in rest.split_inclusive(char::is_whitespace) {
        let name = part.trim_end();
        let name = &name[..name.find(ends).unwrap_or(name.len())];
        if done || place(name).is_some() {
            break;
        }
        if name.contains(['/', '\\']) {
            more = at + name.trim_end_matches(':').len();
        }
        at += part.len();
        // A quote, a `: ` or the line's end ends it.
        done = name.len() < part.trim_end().len() || name.ends_with(':') || part.ends_with('\n');
    }
    more
}

/// What stands for `word` where it is an address or a path.
fn place(word: &str) -> Option<&'static str> {
    // The `:` after it is not its own, but an IPv6 one may end in `::`.
    let bare = word.trim_end_matches(['.', ';']);
    // `::` alone is a sign in prose as often as an address, and names none.
    let ip = |said: &str| {
        said != "::" && (said.parse::<IpAddr>().is_ok() || said.parse::<SocketAddr>().is_ok())
    };
    if word.contains("://")
        || word.contains('@') && word.contains('.')
        || ip(bare)
        || bare.strip_suffix(':').is_some_and(ip)
    {
        return Some("<address>");
    }
    let drive = word.len() > 2
        && word.as_bytes()[0].is_ascii_alphabetic()
        && word.as_bytes()[1] == b':'
        && matches!(word.as_bytes()[2], b'\\' | b'/');
    let path = word.starts_with('/') || word.starts_with('~') || word.starts_with("\\\\") || drive;
    path.then_some(PATH)
}

/// Whether a part of `word` reads as no word: a key, a hash, an ID.
fn opaque(word: &str) -> bool {
    let shaped = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/');
    word.split(|c| !shaped(c)).any(|part| {
        let most = match part.contains(|c: char| c.is_ascii_digit()) {
            true => WORD,
            false => LETTERS,
        };
        part.len() > most || KEYS.iter().any(|key| part.starts_with(key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every secret here is made up.
    #[test]
    fn a_line_goes_on_without_its_places_and_opaque_words() {
        let said = |text: &str| line(text).unwrap();
        assert_eq!(said("bad revision 'nope'"), "bad revision 'nope'");
        assert_eq!(
            said("unable to access 'https://ann:made-up@host.example/a.git/': 403"),
            "unable to access '<address>': 403"
        );
        assert_eq!(said("cannot open /home/ann/x.txt"), "cannot open <path>");
        assert_eq!(said("cannot open C:\\Users\\ann"), "cannot open <path>");
        assert_eq!(
            said("used at '/home/ann/my work' now"),
            "used at '<path>' now"
        );
        assert_eq!(said("used at '/home/ann/my work"), "used at '<path>");
        assert_eq!(
            places("cannot open `/home/ann/my x': Permission denied"),
            "cannot open `<path>': Permission denied"
        );
        assert_eq!(
            places("at \"/home/ann/x y\nthen '/home/ann/z' (é)\n"),
            "at \"<path>\nthen '<path>' (é)\n"
        );
        // One in no quotes goes on to the last folder named in it.
        for (text, clean) in [
            (
                r"cannot remove C:\Users\Ann M\x y\z: denied",
                "cannot remove <path>: denied",
            ),
            ("read /home/ann m/x n=1", "read <path> n=1"),
            (
                "from /home/ann to /srv/x, or not",
                "from <path> to <path>, or not",
            ),
            (
                "read /home/ann/x: this and/or that",
                "read <path> this and/or that",
            ),
            ("lock=/home/ann m/x", "lock=<path>"),
        ] {
            assert_eq!(said(text), clean);
        }
        assert_eq!(
            places("at /home/ann m/x (y/z)\nb/c"),
            "at <path> (y/z)\nb/c"
        );
        assert_eq!(places("lock=/home/ann m/x n=1"), "lock=<path> n=1");
        assert_eq!(places("/home/a=b/c ? a=b :: c"), "<path> ? a=b :: c");
        assert_eq!(places("at /home/ann\nb/c"), "at <path>\nb/c");
        assert_eq!(said("asked by ann@host.example"), "asked by <address>");
        for address in [
            "https://host.example/cb?a=b1",
            "192.0.2.7",
            "192.0.2.7:80",
            "2001:db8::7",
            "2001:db8::",
            "[2001:db8::7]:80",
        ] {
            assert_eq!(said(&format!("no {address} there")), "no <address> there");
            for end in ["", ".", ":", ";"] {
                for clean in [places, |text: &str| line(text).unwrap()] {
                    assert_eq!(clean(&format!("no {address}{end}")), "no <address>");
                    assert_eq!(clean(&format!("at={address}{end}")), "at=<address>");
                }
            }
        }
        assert_eq!(said("at=192.0.2.7 v=0.6109.0"), "at=<address> v=0.6109.0");
        for key in KEYS {
            assert_eq!(said(&format!("said {key}madeup")), "said <id>");
        }
        assert_eq!(said("said key=sk-madeup"), "said key=<id>");
        assert_eq!(said("lock=/home/ann/x"), "lock=<path>");
        assert_eq!(said("said 0123456789abcdef0123"), "said <id>");
        assert_eq!(said("said x:0123456789abcdef0123."), "said <id>");
        assert_eq!(
            said("banda_git::run took 12 ms"),
            "banda_git::run took 12 ms"
        );
    }

    #[test]
    fn a_line_that_may_name_a_secret_is_none() {
        for text in [
            "Authorization: Basic made-up",
            "the password is made-up",
            "API_KEY=made-up",
            "api-key made-up",
            "BANDA_TOKEN=made-up",
            "-----BEGIN PRIVATE KEY-----",
            "Set-Cookie: a=b",
        ] {
            assert_eq!(line(text), None, "{text}");
        }
    }
}
