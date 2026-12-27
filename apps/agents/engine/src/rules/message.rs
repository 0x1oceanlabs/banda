//! What a message may hold: its text, its images, the files it carries
//! and the settings it is sent with, and the Thread's title it gives.

pub mod silence;

use super::title::{one_line, plain};
use crate::model::{Body, Field, Image, ImageId, Input, ThreadId, WrittenFrom};
use banda_kernel::{Participant, Refusal, clean_name};
use std::collections::HashSet;

/// The visible field on page `page`, if it accepts plain words. Each
/// choice shares a page with the field for the Person's own answer.
/// Never take a title, an answer or a default from the caller.
pub(crate) fn draft_field(card: &Body, page: u32) -> Option<&Field> {
    let Body::Question {
        form: Some(form), ..
    } = card
    else {
        return None;
    };
    let others: HashSet<_> = form.iter().filter_map(|f| f.other.as_deref()).collect();
    let field = form
        .iter()
        .filter(|f| !others.contains(f.id.as_str()))
        .nth(page.checked_sub(1)? as usize)?;
    let own = match &field.other {
        Some(id) => form.iter().find(|f| f.id == *id)?,
        None => field,
    };
    (!field.secret && !own.secret && matches!(own.input, Input::Text { format: None, .. }))
        .then_some(field)
}

/// How freely an Agent acts is a Person's choice: an Agent sends a message
/// with the settings its Thread has, and changes none.
pub fn may_choose(author: Participant) -> Result<(), Refusal> {
    match author {
        Participant::Person(_) => Ok(()),
        Participant::Agent(_) | Participant::Machine(_) => Err(Refusal::forbidden(
            "Only a Person chooses how freely an Agent acts.",
        )),
    }
}

/// The command that clears the conversation `text` starts with, by the name
/// it has there, if it does, with more after it or not: `/clear`, or
/// another name Claude Code has for it (#4733).
pub fn clears_by(text: &str) -> Option<&str> {
    let name = text.split(char::is_whitespace).next()?.strip_prefix('/')?;
    ["clear", "reset", "new"].contains(&name).then_some(name)
}

/// A Thread's title: the start of its first message, on one line, as it
/// reads (#4334).
pub fn title(text: &str, images: &[Image]) -> String {
    if text.trim().is_empty() {
        return match images {
            [one] => one.name.clone().unwrap_or_else(|| "An image".to_owned()),
            _ => format!("{} images", images.len()),
        };
    }
    short(&plain::text(text))
}

/// `text` on one line of at most 60 characters, as a list says it.
pub fn short(text: &str) -> String {
    const LONGEST: usize = 60;
    let line = one_line(text);
    if line.chars().count() <= LONGEST {
        return line;
    }
    let mut short: String = line.chars().take(LONGEST - 1).collect();
    short.push('…');
    short
}

/// The kinds of image a message can carry, as T3 Code takes them, and the
/// first bytes each kind's file starts with.
const IMAGE_KINDS: [(&str, &[u8]); 4] = [
    ("image/png", b"\x89PNG\r\n\x1a\n"),
    ("image/jpeg", b"\xff\xd8\xff"),
    ("image/gif", b"GIF8"),
    ("image/webp", b"RIFF"),
];
pub(crate) const MB: usize = 1024 * 1024;
/// The largest image, the most images and the most of their bytes one
/// message carries, as in T3 Code.
pub(crate) const LARGEST_IMAGE: usize = 10 * MB;
const MOST_IMAGES: usize = 100;
const MOST_IMAGE_BYTES: usize = 80 * MB;

/// Refuses `size` bytes past `largest`, in words that say `what` they are.
fn at_most(size: u64, largest: usize, what: &str) -> Result<(), Refusal> {
    if size > largest as u64 {
        return Err(Refusal::invalid(format!(
            "{what} can be at most {} MB.",
            largest / MB
        )));
    }
    Ok(())
}

/// Whether `size` bytes may go up for an image `attach` takes
/// (`agents.upload`): at most what it takes, so a ticket is never for
/// more.
pub fn may_upload(size: u64) -> Result<(), Refusal> {
    at_most(size, LARGEST_IMAGE, "An image")
}

/// The kind of image `bytes` are by their first bytes, of those a
/// message can carry.
pub fn image_kind(bytes: &[u8]) -> Option<&'static str> {
    IMAGE_KINDS
        .iter()
        .find(|(kind, starts)| {
            bytes.starts_with(starts)
                && (*kind != "image/webp" || bytes.get(8..12) == Some(b"WEBP"))
        })
        .map(|(kind, _)| *kind)
}

/// Whether `bytes` can go with a message as an image of kind `mime`.
pub fn may_attach(mime: &str, bytes: &[u8]) -> Result<(), Refusal> {
    may_carry_kind(mime)?;
    at_most(bytes.len() as u64, LARGEST_IMAGE, "An image")?;
    if image_kind(bytes) != Some(mime) {
        return Err(Refusal::invalid(format!(
            "This file is not a {mime} image."
        )));
    }
    Ok(())
}

/// The kind of image `mime` names, of those a message carries.
pub fn image_kind_of(mime: &str) -> Option<&'static str> {
    IMAGE_KINDS
        .iter()
        .map(|(kind, _)| *kind)
        .find(|kind| *kind == mime)
}

/// Whether a message can carry an image of kind `mime`.
pub fn may_carry_kind(mime: &str) -> Result<(), Refusal> {
    if image_kind_of(mime).is_none() {
        return Err(Refusal::invalid(
            "A message can carry PNG, JPEG, GIF and WebP images.",
        ));
    }
    Ok(())
}

/// Whether a message of `text` can carry the images it names.
pub fn may_send(text: &str, images: &[ImageId]) -> Result<(), Refusal> {
    if text.trim().is_empty() && images.is_empty() {
        return Err(Refusal::invalid("A message needs some text or an image."));
    }
    if images.len() > MOST_IMAGES {
        return Err(Refusal::invalid(format!(
            "A message can carry at most {MOST_IMAGES} images."
        )));
    }
    let named: HashSet<_> = images.iter().collect();
    if named.len() < images.len() {
        return Err(Refusal::invalid("A message carries each image once."));
    }
    Ok(())
}

/// Whether the images a message carries fit in it together.
pub fn may_carry(images: &[Image]) -> Result<(), Refusal> {
    let bytes: usize = images.iter().map(|image| image.size as usize).sum();
    if bytes > MOST_IMAGE_BYTES {
        return Err(Refusal::invalid(format!(
            "A message's images can be at most {} MB together.",
            MOST_IMAGE_BYTES / MB
        )));
    }
    Ok(())
}

/// What becomes of a message's images when `harness` takes none: it gets
/// the text alone, which a notice says; a message of images alone cannot
/// go, which the error says.
pub fn without_images(harness: &str, text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err(format!(
            "{harness} does not take images, and this message holds nothing else."
        ));
    }
    Ok(format!(
        "{harness} does not take images, so it got the text alone."
    ))
}

/// Where a Person's message says it was written from, as the engine keeps
/// it (ADR 0122, decision 2): the machine's name cleaned as a window cleans
/// it; none when nothing is left of it, or an Agent wrote it.
pub fn written_from(author: Participant, from: Option<WrittenFrom>) -> Option<WrittenFrom> {
    if !matches!(author, Participant::Person(_)) {
        return None;
    }
    let WrittenFrom { machine, here } = from?;
    let machine = machine_said(Some(machine))?;
    Some(WrittenFrom { machine, here })
}

/// The name a machine said of itself, cleaned as a window cleans a
/// machine's name; none for one that says nothing.
pub fn machine_said(said: Option<String>) -> Option<String> {
    let name = clean_name(&said?);
    (!name.is_empty()).then_some(name)
}

/// What Banda calls another machine whose name it does not have: in a
/// message, a card, or a Task's move.
pub const ANOTHER: &str = "another machine";

/// The line the Agent reads before a message written from `now`, when its
/// session was last told of `before` (ADR 0122, decision 3): none when it
/// did not change, and none for the Thread's own machine unless it was
/// told of another. The name is quoted as Rust quotes a string, so a `"`
/// in it is no end of it.
pub fn from_machine(now: Option<&WrittenFrom>, before: Option<&WrittenFrom>, text: &str) -> String {
    let Some(now) = now.filter(|&now| Some(now) != before) else {
        return text.to_owned();
    };
    let machine = &now.machine;
    let said = if !now.here {
        format!(
            "Your Person writes this from their machine {machine:?}, not from this one: \
             a file or path they name is there, not here, and a setting you change here \
             does not change theirs."
        )
    } else if before.is_some_and(|before| !before.here) {
        format!("Your Person writes this from this machine, {machine:?}, again.")
    } else {
        return text.to_owned();
    };
    format!("{said}\n\n{text}")
}

/// What a quote of a message says: the first line of its words, or that
/// it was images, as a reply and a reaction name it (#2742, rows 68, 81).
pub fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    line.unwrap_or("(images)").to_owned()
}

/// A message as its Agent reads it when it answers another of its Thread
/// (#2742, row 68): the first line of that one, `quoted`, before it.
pub fn replying(quoted: Option<&str>, text: &str) -> String {
    match quoted {
        Some(quoted) => format!("In reply to:\n> {quoted}\n\n{text}"),
        None => text.to_owned(),
    }
}

/// The Thread an Agent writes from: its own. An Agent of no Thread, as
/// one a test makes up, writes nowhere.
pub fn own_thread(thread: Option<ThreadId>) -> Result<ThreadId, Refusal> {
    thread.ok_or_else(|| Refusal::forbidden("An Agent writes from its own Task."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_never_names_a_secret_or_a_typed_field() {
        let card: Body = serde_json::from_value(serde_json::json!({
            "kind": "question", "state": "open", "title": "Fill in", "choices": [],
            "form": [
                {"id": "password", "title": "Password", "secret": true, "input": {"kind": "text"}},
                {"id": "email", "title": "Address", "input": {"kind": "text", "format": "email"}},
                {"id": "choice", "title": "Pick", "other": "own", "input": {"kind": "choice", "choices": []}},
                {"id": "own", "title": "Other", "secret": true, "input": {"kind": "text"}},
                {"id": "note", "title": "Note", "input": {"kind": "text"}}
            ]
        })).unwrap();
        for page in [1, 2, 3, 5] {
            assert!(draft_field(&card, page).is_none());
        }
        assert_eq!(draft_field(&card, 4).unwrap().title, "Note");
    }

    #[test]
    fn only_a_command_that_clears_does() {
        for (text, name) in [
            ("/clear", "clear"),
            ("/reset", "reset"),
            ("/clear now", "clear"),
            ("/new\nand go", "new"),
        ] {
            assert_eq!(clears_by(text), Some(name), "{text}");
        }
        for text in [
            "/clearing",
            "/new/file.rs fails",
            "please /clear",
            "clear",
            "",
        ] {
            assert_eq!(clears_by(text), None, "{text}");
        }
    }

    #[test]
    fn a_reply_reads_what_it_answers_first() {
        assert_eq!(
            replying(Some("Pricing asks: seats or machines?"), "Seats."),
            "In reply to:\n> Pricing asks: seats or machines?\n\nSeats."
        );
        assert_eq!(replying(None, "Seats."), "Seats.");
    }

    #[test]
    fn an_agent_writes_from_its_own_task() {
        let nowhere = own_thread(None).unwrap_err();
        assert_eq!(nowhere.message, "An Agent writes from its own Task.");
    }

    #[test]
    fn a_persons_machine_is_kept_clean_and_an_agents_not_at_all() {
        let from = |machine: &str| {
            Some(WrittenFrom {
                machine: machine.to_owned(),
                here: false,
            })
        };
        let person = Participant::Person(banda_kernel::PersonId::new());
        let kept = written_from(
            person,
            from(" Mac\u{202E}Book\u{7} Pro\u{2028} and a long tail "),
        );
        assert_eq!(kept.unwrap().machine, "MacBook Pro and");
        assert_eq!(written_from(person, from("\u{200B} ")), None);
        let agent = Participant::Agent(banda_kernel::AgentId::new());
        assert_eq!(written_from(agent, from("arc")), None);
    }

    #[test]
    fn the_line_goes_only_when_the_machine_changed() {
        let mac = WrittenFrom {
            machine: "Mac".into(),
            here: false,
        };
        let arc = WrittenFrom {
            machine: "arc".into(),
            here: true,
        };
        let line = |now, before| from_machine(now, before, "hi");
        assert!(
            line(Some(&mac), None)
                .starts_with("Your Person writes this from their machine \"Mac\"")
        );
        assert!(line(Some(&mac), Some(&arc)).ends_with("\n\nhi"));
        assert_eq!(line(Some(&mac), Some(&mac)), "hi");
        assert_eq!(line(Some(&arc), None), "hi");
        assert_eq!(line(None, Some(&mac)), "hi");
        assert_eq!(
            line(Some(&arc), Some(&mac)),
            "Your Person writes this from this machine, \"arc\", again.\n\nhi"
        );
    }

    #[test]
    fn a_title_is_one_short_line() {
        assert_eq!(title("  Fix\nthe   report ", &[]), "Fix the report");
        let long = title(&"word ".repeat(30), &[]);
        assert_eq!(long.chars().count(), 60);
        assert!(long.ends_with('…'));
        // Cut as it reads, not as it is written.
        let link = format!("**See** [it](https://{}) now", "x".repeat(80));
        assert_eq!(title(&link, &[]), "See it now");
    }

    #[test]
    fn a_message_of_images_alone_is_named_after_them() {
        let image = |name: Option<&str>| Image {
            id: ImageId::new(),
            mime: "image/png".to_owned(),
            size: 1,
            name: name.map(str::to_owned),
        };
        assert_eq!(title(" ", &[image(Some("shot.png"))]), "shot.png");
        assert_eq!(title("", &[image(None)]), "An image");
        assert_eq!(title("", &[image(None), image(None)]), "2 images");
        assert_eq!(title("Look", &[image(None)]), "Look");
    }

    #[test]
    fn an_image_is_one_of_four_kinds_its_bytes_bear_out() {
        let png = b"\x89PNG\r\n\x1a\n....";
        assert_eq!(may_attach("image/png", png), Ok(()));
        assert_eq!(may_attach("image/jpeg", b"\xff\xd8\xff\xe0"), Ok(()));
        assert_eq!(may_attach("image/gif", b"GIF89a"), Ok(()));
        assert_eq!(may_attach("image/webp", b"RIFF\0\0\0\0WEBPVP8 "), Ok(()));
        assert!(may_attach("image/webp", b"RIFF\0\0\0\0WAVEfmt ").is_err());
        assert!(may_attach("image/jpeg", png).is_err(), "a PNG named a JPEG");
        assert!(may_attach("image/svg+xml", b"<svg/>").is_err());
        let large = [png.as_slice(), &vec![0; LARGEST_IMAGE]].concat();
        assert_eq!(
            may_attach("image/png", &large).unwrap_err().message,
            "An image can be at most 10 MB."
        );
    }

    #[test]
    fn a_message_carries_some_text_or_images_each_once_and_not_too_many() {
        let one = ImageId::new();
        assert!(may_send(" ", &[]).is_err());
        assert_eq!(may_send("", &[one]), Ok(()));
        assert!(may_send("look", &[one, one]).is_err());
        let many: Vec<_> = (0..=MOST_IMAGES).map(|_| ImageId::new()).collect();
        assert!(may_send("look", &many).is_err());
        assert_eq!(may_send("look", &many[1..]), Ok(()));

        let image = |size| Image {
            id: ImageId::new(),
            mime: "image/png".to_owned(),
            size,
            name: None,
        };
        let full = (LARGEST_IMAGE as u32, MOST_IMAGE_BYTES as u32);
        assert_eq!(may_carry(&vec![image(full.0); 8]), Ok(()));
        assert!(may_carry(&[vec![image(full.0); 8], vec![image(1)]].concat()).is_err());
        assert_eq!(may_carry(&[image(full.1)]), Ok(()));
    }
}
