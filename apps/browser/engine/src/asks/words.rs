//! How long what the browser asks and tells may be, and how an address an
//! Agent named reads in it.

/// How long a Question's note may be, and what an Agent is told, in
/// characters: the Tasks' App lets go of a longer one, or of two lines.
const NOTE: usize = 300;
pub(super) const SAYS: usize = 500;

/// How much of an address is said at most.
const ADDRESS: usize = 120;

/// `words` in one line, or as many of their first characters as leave room
/// in `most` for the mark that says there were more.
pub(super) fn short(words: &str, most: usize) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= most {
        return words;
    }
    let kept = words.chars().take(most.saturating_sub(1));
    kept.chain(['…']).collect()
}

/// The address `url`, as the Person and an Agent read it: as the browser
/// asks for it, so that no words, line or direction of another's stand in
/// it, without a name and password, and short.
pub(crate) fn shown(url: &str) -> String {
    let Ok(mut url) = url::Url::parse(url) else {
        return String::new();
    };
    // Refused only of an address with no host, which has neither.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    short(url.as_str(), ADDRESS)
}

/// The note of a Question on the address `url`, which waits on a tab of
/// the Person's own, before what its `choices` mean.
pub(super) fn goes_to(url: &str, choices: &str) -> String {
    let says = |to: &str| {
        format!(
            "Once you allow it, the tab goes to {to}, signed in as you. Nothing loads before. \
             {choices}"
        )
    };
    let room = NOTE.saturating_sub(says("").chars().count());
    says(&short(&shown(url), room))
}
