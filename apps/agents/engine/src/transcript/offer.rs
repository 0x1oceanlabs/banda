//! What the Harness offers in a Thread, its slash commands and skills
//! among the rest, written only when it changed.

use crate::acp::Running;
use crate::model::{Fact, Offer, ThreadId};
use crate::store;
use crate::{clearing, emit};
use banda_kernel::{Error, Participant, Tx};

/// Writes what the Harness offers in the Thread, with Banda's own command,
/// when that changed. A
/// session that has not said its commands yet leaves the Thread's slash
/// commands and skills.
pub fn offered(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    running: &Running,
) -> Result<(), Error> {
    let before = store::offer(tx.sql(), thread)?;
    let said = running.commands.as_ref();
    let offer = Offer {
        slash_commands: kept(
            &before.slash_commands,
            &clearing::offered(said.map_or(&before.slash_commands, |c| &c.slash_commands)),
        ),
        skills: kept(&before.skills, said.map_or(&before.skills, |c| &c.skills)),
        ..running.offer.clone()
    };
    if before == offer {
        return Ok(());
    }
    if tracing::enabled!(tracing::Level::DEBUG) {
        let commands = told_apart(&before.slash_commands, &offer.slash_commands, |c| &c.name);
        let skills = told_apart(&before.skills, &offer.skills, |s| &s.name);
        if commands.is_some() || skills.is_some() {
            tracing::debug!(%thread, ?commands, ?skills, "the offer changed");
        }
    }
    store::set_offer(tx.sql(), thread, &offer)?;
    emit(tx, agent, thread, &Fact::ThreadOffered { thread, offer })
}

/// What the Harness `said`, or what was kept `before` when it holds the
/// same in another order: a Harness that says its commands again in a new
/// order writes no offer (#3533).
fn kept<T: Clone + Ord>(before: &[T], said: &[T]) -> Vec<T> {
    fn sorted<T: Ord>(list: &[T]) -> Vec<&T> {
        let mut list = list.iter().collect::<Vec<_>>();
        list.sort();
        list
    }
    let same = before == said || sorted(before) == sorted(said);
    if same { before } else { said }.to_vec()
}

/// The names of what `now` has that `before` had not (`+`), had and has
/// not (`-`), and has told otherwise (`~`), or none where the two hold
/// the same: names alone, never a command's text, so the engine's log
/// says which comes and goes (#3533). A name said twice is read as its
/// first.
fn told_apart<T: PartialEq>(
    before: &[T],
    now: &[T],
    name: impl Fn(&T) -> &String,
) -> Option<Vec<String>> {
    let mut names = Vec::new();
    for one in now {
        match before.iter().find(|was| name(was) == name(one)) {
            None => names.push(format!("+{}", name(one))),
            Some(was) if was != one => names.push(format!("~{}", name(one))),
            Some(_) => {}
        }
    }
    for was in before {
        if !now.iter().any(|one| name(one) == name(was)) {
            names.push(format!("-{}", name(was)));
        }
    }
    (!names.is_empty()).then_some(names)
}

#[cfg(test)]
mod tests {
    use super::{kept, told_apart};

    #[test]
    fn commands_said_again_in_another_order_keep_the_order_kept() {
        let before = ["compact", "review", "init"];
        assert_eq!(kept(&before, &["init", "compact", "review"]), before);
        // One swapped for another is a change, in the order said.
        let said = ["init", "compact", "plan"];
        assert_eq!(kept(&before, &said), said);
        assert_eq!(kept(&before, &["compact", "review"]), ["compact", "review"]);
        // As many of each, not only the same names.
        let twice = ["compact", "compact", "init"];
        assert_eq!(
            kept(&twice, &["compact", "init", "init"]),
            ["compact", "init", "init"]
        );
    }

    #[test]
    fn what_comes_goes_and_is_told_otherwise_is_named_by_its_name_alone() {
        fn of(list: &[(&str, &str)]) -> Vec<(String, String)> {
            let owned = |(name, text): &(&str, &str)| (name.to_string(), text.to_string());
            list.iter().map(owned).collect()
        }
        let before = of(&[("compact", "a"), ("review", "b"), ("init", "c")]);
        let now = of(&[("init", "c"), ("compact", "a2"), ("plan", "d")]);
        let names = told_apart(&before, &now, |(name, _)| name).unwrap();
        assert_eq!(names, ["~compact", "+plan", "-review"]);
        // The same in another order names nothing.
        let again = of(&[("init", "c"), ("compact", "a"), ("review", "b")]);
        assert_eq!(told_apart(&before, &again, |(name, _)| name), None);
    }
}
