//! Many renames in one, as `files.rename_all` asks (ADR 0073, decision
//! 10; P1-10), each by `files.rename`'s own code: in an order its plan
//! makes, so none names a thing over another, answering what undoes as
//! many as ran. The plan is pure, so plain tests cover it.

use crate::entry::entry;
use crate::model::{RenameAllAsk, RenameAsk, RenamedAll};
use crate::{Files, ops, shown};
use banda_kernel::{Call, Refusal};
use std::collections::HashSet;
use std::path::Path;

impl Files {
    /// Renames each of `ask`'s, in [`in_order`]'s order, each as
    /// `files.rename` does; it stops at the first it cannot do, refused if
    /// that is the first, and says what it did, why it stopped and what
    /// undoes what moved.
    pub(crate) async fn rename_all(
        &self,
        call: Call,
        ask: RenameAllAsk,
    ) -> Result<RenamedAll, Refusal> {
        let call = &call;
        // Each as the disk names it, as `files.rename` answers it, so one
        // asked two ways is one.
        let asked = (ask.renames.into_iter())
            .map(|one| {
                let path = shown(&entry(call, &one.path)?);
                Ok(RenameAsk { path, ..one })
            })
            .collect::<Result<Vec<_>, Refusal>>()?;
        // Each that ran, from where to where, in its order.
        let mut ran: Vec<(String, String)> = Vec::new();
        let mut failed = None;
        let taken = |path: &str| ops::there(Path::new(path));
        for step in in_order(&asked, &taken) {
            let from = step.path.clone();
            match self.renamed(call, step).await {
                Ok(mut done) => ran.push((from, done.paths.remove(0))),
                Err(refusal) if ran.is_empty() => return Err(refusal),
                Err(refusal) => {
                    failed = Some(refusal.message);
                    break;
                }
            }
        }
        let moved = moved(&ran);
        let came: HashSet<&String> = ran.iter().map(|(_, to)| to).collect();
        // Each asked that came to its name, where it is now.
        let paths = (asked.iter())
            .filter(|one| came.contains(&target(&one.path, &one.name)))
            .filter_map(|one| moved.iter().find(|(first, _)| *first == one.path))
            .map(|(_, now)| now.clone())
            .collect();
        Ok(RenamedAll {
            paths,
            undo: undo_of(&moved),
            failed,
        })
    }
}

/// Where `path` goes as `name` asks: beside it, in its folder.
/// Joined as text, by the separator `path` has, so one path written two
/// ways on Windows is never taken for two.
pub fn target(path: &str, name: &str) -> String {
    match path.rfind(std::path::is_separator) {
        Some(at) => format!("{}{name}", &path[..=at]),
        None => name.to_owned(),
    }
}

/// The name of what `path` names.
pub(crate) fn name_of(path: &str) -> String {
    (Path::new(path).file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `renames` in an order that never names a thing over another: the
/// deepest first, rings and all, so what a folder holds goes before the
/// folder, whose path it changes; of those, each whose new name is free
/// first; a ring of names (`a` → `b` → `a`) through a name no one has,
/// `.a.banda-rename`, one `taken` says is free, and back. One to the name
/// it has goes.
pub fn in_order(renames: &[RenameAsk], taken: &dyn Fn(&str) -> bool) -> Vec<RenameAsk> {
    let depth = |path: &str| Path::new(path).components().count();
    // Each where it is now, and where it goes.
    let mut pending: Vec<(String, String)> = (renames.iter())
        .map(|one| (one.path.clone(), target(&one.path, &one.name)))
        .filter(|(from, to)| from != to)
        .collect();
    let mut froms: HashSet<String> = pending.iter().map(|(from, _)| from.clone()).collect();
    let mut steps = Vec::new();
    while let Some(deepest) = pending.iter().map(|(from, _)| depth(from)).max() {
        let here = |(from, _): &(String, String)| depth(from) == deepest;
        let free = (pending.iter()).position(|one| here(one) && !froms.contains(&one.1));
        let at = free.or_else(|| pending.iter().position(here));
        let (from, to) = pending.remove(at.expect("the deepest is pending"));
        froms.remove(&from);
        if free.is_some() {
            let name = name_of(&to);
            steps.push(RenameAsk { path: from, name });
            continue;
        }
        // Every one here waits on another: a ring. One steps aside first.
        let stem = format!(".{}.banda-rename", name_of(&from));
        let aside = (1..)
            .map(|n| match n {
                1 => stem.clone(),
                n => format!("{stem}-{n}"),
            })
            .find(|name| {
                let path = target(&from, name);
                !froms.contains(&path) && !taken(&path)
            })
            .expect("a name is free");
        let path = target(&from, &aside);
        froms.insert(path.clone());
        pending.push((path, to));
        steps.push(RenameAsk {
            path: from,
            name: aside,
        });
    }
    steps
}

/// Each thing `ran` moved, as `(first, now)`: where it was, and where it
/// is after each rename that ran, in its order, from where to where; one
/// in a folder renamed after it is where that folder is now.
pub fn moved(ran: &[(String, String)]) -> Vec<(String, String)> {
    let mut moved: Vec<(String, String)> = Vec::new();
    for (from, to) in ran {
        let mut known = false;
        for (_, now) in &mut moved {
            if now == from {
                now.clone_from(to);
                known = true;
            } else if let Some(rest) = now.strip_prefix(from.as_str())
                && rest.starts_with(std::path::is_separator)
            {
                *now = format!("{to}{rest}");
            }
        }
        if !known {
            moved.push((from.clone(), to.clone()));
        }
    }
    moved
}

/// What undoes what `moved` says moved: each back to its first name, from
/// where it is now, which [`in_order`] orders as it orders any.
pub fn undo_of(moved: &[(String, String)]) -> Vec<RenameAsk> {
    (moved.iter())
        .filter(|(first, now)| first != now)
        .map(|(first, now)| RenameAsk {
            path: now.clone(),
            name: name_of(first),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(renames: &[(&str, &str)]) -> Vec<RenameAsk> {
        (renames.iter())
            .map(|(path, name)| RenameAsk {
                path: (*path).to_owned(),
                name: (*name).to_owned(),
            })
            .collect()
    }

    /// [`in_order`] where no name is taken on the disk.
    fn in_order_free(renames: &[RenameAsk]) -> Vec<RenameAsk> {
        in_order(renames, &|_| false)
    }

    fn said(steps: &[RenameAsk]) -> Vec<(&str, &str)> {
        (steps.iter())
            .map(|one| (one.path.as_str(), one.name.as_str()))
            .collect()
    }

    #[test]
    fn a_name_taken_by_one_renamed_away_waits_for_it() {
        let steps = in_order_free(&asked(&[("/d/a", "b"), ("/d/b", "c")]));
        assert_eq!(said(&steps), [("/d/b", "c"), ("/d/a", "b")]);
    }

    #[test]
    fn a_ring_of_names_goes_through_one_aside() {
        let steps = in_order_free(&asked(&[("/d/a", "b"), ("/d/b", "a")]));
        assert_eq!(
            said(&steps),
            [
                ("/d/a", ".a.banda-rename"),
                ("/d/b", "a"),
                ("/d/.a.banda-rename", "b")
            ]
        );
    }

    #[test]
    fn what_a_folder_holds_goes_before_the_folder_and_its_own_name_not_at_all() {
        let steps = in_order_free(&asked(&[("/d/f", "g"), ("/d/f/x", "y"), ("/d/k", "k")]));
        assert_eq!(said(&steps), [("/d/f/x", "y"), ("/d/f", "g")]);
    }

    #[test]
    fn a_ring_in_a_folder_renamed_too_goes_before_the_folder() {
        let renames = asked(&[("/d/f", "g"), ("/d/f/x", "y"), ("/d/f/y", "x")]);
        assert_eq!(
            said(&in_order_free(&renames)),
            [
                ("/d/f/x", ".x.banda-rename"),
                ("/d/f/y", "x"),
                ("/d/f/.x.banda-rename", "y"),
                ("/d/f", "g"),
            ]
        );
    }

    #[test]
    fn a_ring_steps_aside_to_a_name_no_one_has() {
        let left = |path: &str| path == "/d/.a.banda-rename";
        let steps = in_order(&asked(&[("/d/a", "b"), ("/d/b", "a")]), &left);
        assert_eq!(steps[0].name, ".a.banda-rename-2");
        assert_eq!(said(&steps[2..]), [("/d/.a.banda-rename-2", "b")]);
    }

    #[test]
    fn what_undoes_a_run_puts_each_back_from_where_it_is() {
        // A folder and what it holds.
        let ran = [
            ("/d/f/x".to_owned(), "/d/f/y".to_owned()),
            ("/d/f".to_owned(), "/d/g".to_owned()),
        ];
        let back = undo_of(&moved(&ran));
        assert_eq!(said(&back), [("/d/g/y", "x"), ("/d/g", "f")]);
        assert_eq!(
            said(&in_order_free(&back)),
            [("/d/g/y", "x"), ("/d/g", "f")]
        );
        // A ring stopped half-way: one aside, one moved into its name.
        let ran = [
            ("/d/a".to_owned(), "/d/.a.banda-rename".to_owned()),
            ("/d/b".to_owned(), "/d/a".to_owned()),
        ];
        let back = undo_of(&moved(&ran));
        assert_eq!(said(&back), [("/d/.a.banda-rename", "a"), ("/d/a", "b")]);
        assert_eq!(
            said(&in_order_free(&back)),
            [("/d/a", "b"), ("/d/.a.banda-rename", "a")]
        );
    }
}
