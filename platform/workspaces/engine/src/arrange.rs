//! A Person's arrangement commands: reading, opening, moving, sizing,
//! grouping, setting aside, arranging by Project and taking a window's layout.

use crate::fact::{Aside, Fact};
use crate::folder;
use crate::kept::{LastArrange, keep_arranged, keep_aside, load_arranged, load_aside};
use crate::model::{self, Arrangement, Seed};
use crate::store::{Say, load};
use crate::{
    Arrange, Arranged, Done, Fill, Follow, Height, Maximize, MoveColumn, MovePane, MoveWorkspace,
    NamePane, OneColumn, OneGroup, OnePane, Open, Opened, Regroup, ShowAs, Size, Take, Tidy,
    TileHeight, Update, Word, Workspaces, closed, commands, stood,
};
use banda_kernel::{Call, Nothing, Refusal, Tx};

impl Workspaces {
    pub(crate) async fn stood(&self, call: Call, word: Word) -> Result<Done, Refusal> {
        stood::hear(call, word).await
    }

    pub(crate) async fn list(&self, call: Call, _: Nothing) -> Result<Arranged, Refusal> {
        let whose = self.whose(&call);
        let (at, (workspaces, aside)) = call
            .project()
            .view(move |sql| Ok((load(sql, whose)?, Aside::of(&load_aside(sql, whose)?))))
            .await?;
        Ok(Arranged {
            at,
            workspaces,
            aside,
            device: whose.0,
        })
    }

    pub(crate) async fn set_aside(&self, call: Call, _: Nothing) -> Result<Done, Refusal> {
        let whose = self.whose(&call);
        let how = move |list: &mut Arrangement, tx: &mut Tx<'_>, seed: &Seed| {
            if model::panes(list).next().is_none() {
                return Ok(());
            }
            // The last set aside first: as they come back, it is the one
            // kept of a Task that stands in two.
            let mut aside = std::mem::replace(list, model::start_from(seed));
            aside.extend(load_aside(tx.sql(), whose)?);
            aside.retain(|w| !w.columns.is_empty());
            keep_aside(tx, whose, &aside)
        };
        self.change(&call, Fact::SetAside, None, Say::Aside, how)
            .await
            .map(|()| Done {})
    }

    pub(crate) async fn bring_back(&self, call: Call, _: Nothing) -> Result<Done, Refusal> {
        let (whose, facts) = (self.whose(&call), self.facts());
        let how = move |list: &mut Arrangement, tx: &mut Tx<'_>, seed: &Seed| {
            let aside = load_aside(tx.sql(), whose)?;
            if aside.is_empty() {
                return Ok(());
            }
            // The ones there are now first; what a Task sees in both, once.
            let now = std::mem::replace(list, aside);
            model::take(list, now, &facts, seed)?;
            keep_aside(tx, whose, &[])
        };
        self.change(&call, Fact::BroughtBack, None, Say::Aside, how)
            .await
            .map(|()| Done {})
    }

    pub(crate) async fn open(&self, call: Call, mut open: Open) -> Result<Opened, Refusal> {
        folder::with_folder(&self.folders(), &open.shows.kind, &mut open.shows.args)?;
        if self.grouped.contains(&open.shows.kind) {
            open.grouped.get_or_insert(true);
        }
        // Whether its Project is of no Project the engine says itself
        // where it knows the Project, as it says `grouped`: of its own it
        // takes no one's word (ADR 0110, decision 6).
        if let Some(known) = self.scratch(&call, open.shows.project).await {
            open.scratch = Some(known);
        }
        let facts = self.facts();
        let (pane, new) = self
            .change(
                &call,
                Fact::Opened,
                None,
                Say::Whole,
                move |list, _, seed| Ok(commands::open(list, open, &facts, seed)?),
            )
            .await?;
        Ok(Opened { pane, new })
    }

    pub(crate) async fn close(&self, call: Call, one: OnePane) -> Result<Done, Refusal> {
        let pane = one.pane;
        let facts = self.facts();
        self.done(
            &call,
            Fact::Closed,
            pane,
            Say::Whole,
            move |list, _, seed| Ok(closed::close(list, pane, &facts, seed)?),
        )
        .await
    }

    pub(crate) async fn reopen(&self, call: Call, one: OneGroup) -> Result<Opened, Refusal> {
        let (group, facts) = (one.group, self.facts());
        let (pane, new) = self
            .change(
                &call,
                Fact::Opened,
                None,
                Say::Whole,
                move |list, _, seed| Ok(closed::reopen(list, group, &facts, seed)?),
            )
            .await?;
        Ok(Opened { pane, new })
    }

    pub(crate) async fn update(&self, call: Call, update: Update) -> Result<Done, Refusal> {
        let Update { pane, mut args } = update;
        let folders = self.folders();
        self.done(
            &call,
            Fact::Updated,
            pane,
            Say::Args(pane),
            move |list, _, _| {
                folder::of_pane(&folders, list, pane, &mut args)?;
                Ok(model::update(list, pane, args)?)
            },
        )
        .await
    }

    pub(crate) async fn name_pane(&self, call: Call, name: NamePane) -> Result<Done, Refusal> {
        let NamePane { pane, named } = name;
        self.done(
            &call,
            Fact::Named,
            pane,
            Say::Named(pane),
            move |list, _, _| Ok(model::name(list, pane, named)?),
        )
        .await
    }

    pub(crate) async fn move_pane(&self, call: Call, moving: MovePane) -> Result<Done, Refusal> {
        let facts = self.facts();
        let pane = moving.pane;
        self.done(
            &call,
            Fact::Moved,
            pane,
            Say::Whole,
            move |list, _, seed| Ok(commands::move_pane(list, moving, &facts, seed)?),
        )
        .await
    }

    pub(crate) async fn move_column(
        &self,
        call: Call,
        moving: MoveColumn,
    ) -> Result<Done, Refusal> {
        self.moving(call, moving, false).await
    }

    /// Moves a column, or with `whole` the Group it is in, where the row
    /// lets it go.
    async fn moving(&self, call: Call, moving: MoveColumn, whole: bool) -> Result<Done, Refusal> {
        let facts = self.facts();
        let column = moving.column;
        self.done(
            &call,
            Fact::Moved,
            column,
            Say::Whole,
            move |list, _, seed| Ok(commands::move_column(list, moving, whole, &facts, seed)?),
        )
        .await
    }

    pub(crate) async fn move_workspace(
        &self,
        call: Call,
        moving: MoveWorkspace,
    ) -> Result<Done, Refusal> {
        let MoveWorkspace { workspace, index } = moving;
        self.done(
            &call,
            Fact::Moved,
            workspace,
            Say::Whole,
            move |list, _, _| Ok(model::move_workspace(list, workspace, index)?),
        )
        .await
    }

    pub(crate) async fn size(&self, call: Call, size: Size) -> Result<Done, Refusal> {
        let Size { column, width } = size;
        self.done(&call, Fact::Sized, column, Say::Whole, move |list, _, _| {
            Ok(model::size(list, column, width)?)
        })
        .await
    }

    pub(crate) async fn height(&self, call: Call, height: Height) -> Result<Done, Refusal> {
        let Height { pane, height } = height;
        self.done(
            &call,
            Fact::Heightened,
            pane,
            Say::Whole,
            move |list, _, _| Ok(model::height(list, pane, height)?),
        )
        .await
    }

    pub(crate) async fn tile_height(&self, call: Call, tile: TileHeight) -> Result<Done, Refusal> {
        let TileHeight { column, height } = tile;
        self.done(&call, Fact::Tiled, column, Say::Whole, move |list, _, _| {
            Ok(model::tile_height(list, column, height)?)
        })
        .await
    }

    pub(crate) async fn even(&self, call: Call, one: OneColumn) -> Result<Done, Refusal> {
        let column = one.column;
        self.done(
            &call,
            Fact::Evened,
            column,
            Say::Whole,
            move |list, _, _| Ok(model::even(list, column)?),
        )
        .await
    }

    pub(crate) async fn maximize(&self, call: Call, maximize: Maximize) -> Result<Done, Refusal> {
        let Maximize { column, full } = maximize;
        self.done(
            &call,
            Fact::Maximized,
            column,
            Say::Whole,
            move |list, _, _| Ok(model::maximize(list, column, full)?),
        )
        .await
    }

    pub(crate) async fn display(&self, call: Call, show: ShowAs) -> Result<Done, Refusal> {
        let ShowAs { column, display } = show;
        self.done(
            &call,
            Fact::Displayed,
            column,
            Say::Whole,
            move |list, _, _| Ok(model::display(list, column, display)?),
        )
        .await
    }

    pub(crate) async fn group(&self, call: Call, one: OneColumn) -> Result<Done, Refusal> {
        let column = one.column;
        self.done(
            &call,
            Fact::Grouped,
            column,
            Say::Whole,
            move |list, _, seed| Ok(model::group(list, column, seed)?),
        )
        .await
    }

    pub(crate) async fn regroup(&self, call: Call, regroup: Regroup) -> Result<Done, Refusal> {
        let Regroup { column, toward } = regroup;
        self.done(
            &call,
            Fact::Regrouped,
            column,
            Say::Whole,
            move |list, _, _| Ok(model::regroup(list, column, toward)?),
        )
        .await
    }

    pub(crate) async fn move_group(&self, call: Call, moving: MoveColumn) -> Result<Done, Refusal> {
        self.moving(call, moving, true).await
    }

    pub(crate) async fn fill(&self, call: Call, fill: Fill) -> Result<Done, Refusal> {
        let Fill { column, fill } = fill;
        self.done(
            &call,
            Fact::Filled,
            column,
            Say::Whole,
            move |list, _, _| Ok(model::fill(list, column, fill)?),
        )
        .await
    }

    pub(crate) async fn tidy(&self, call: Call, tidy: Tidy) -> Result<Done, Refusal> {
        self.change(&call, Fact::Tidied, None, Say::Whole, move |list, _, _| {
            model::tidy(list, tidy.keep, &tidy.projects);
            Ok(())
        })
        .await
        .map(|()| Done {})
    }

    pub(crate) async fn arrange(&self, call: Call, arrange: Arrange) -> Result<Done, Refusal> {
        let leads = (arrange.leads).unwrap_or_else(|| self.grouped.iter().cloned().collect());
        let whose = self.whose(&call);
        self.change(
            &call,
            Fact::Arranged,
            None,
            Say::Whole,
            move |list, tx, seed| {
                let before = list.clone();
                model::arrange(list, &arrange.projects, arrange.only, &leads, seed);
                // Undo puts back the Person's Arrange of every Project, and
                // none past one that moved nothing. One with `only`, as a
                // Thread made a Project's, is another change.
                if arrange.only.is_some() {
                    return Ok(());
                }
                let after = list.clone();
                let last = (after != before).then_some(LastArrange { before, after });
                keep_arranged(tx, whose, last.as_ref())
            },
        )
        .await
        .map(|()| Done {})
    }

    pub(crate) async fn follow(&self, call: Call, mut follow: Follow) -> Result<Done, Refusal> {
        let facts = self.facts();
        if follow.leads.is_none() {
            follow.leads = Some(self.grouped.iter().cloned().collect());
        }
        let folders = self.folders();
        self.change(
            &call,
            Fact::Moved,
            None,
            Say::Whole,
            move |list, _, seed| {
                for moved in &mut follow.panes {
                    if let Some(args) = &mut moved.args {
                        folder::of_pane(&folders, list, moved.pane, args)?;
                    }
                }
                commands::follow(list, follow, &facts, seed)?;
                Ok(())
            },
        )
        .await
        .map(|()| Done {})
    }

    pub(crate) async fn unarrange(&self, call: Call, _: Nothing) -> Result<Done, Refusal> {
        let whose = self.whose(&call);
        let how = move |list: &mut Arrangement, tx: &mut Tx<'_>, _: &Seed| {
            let Some(last) = load_arranged(tx.sql(), whose)? else {
                return Err(Refusal::conflict("There is no Arrange to undo.").into());
            };
            model::unarrange(list, last.before, &last.after)?;
            keep_arranged(tx, whose, None)
        };
        self.change(&call, Fact::Unarranged, None, Say::Whole, how)
            .await
            .map(|()| Done {})
    }

    pub(crate) async fn take(&self, call: Call, take: Take) -> Result<Done, Refusal> {
        let (row, facts) = (self.whose(&call).row(), self.facts());
        self.change(
            &call,
            Fact::Taken,
            None,
            Say::Whole,
            move |list, tx, seed| {
                let taken: bool = tx.sql().query_row(
                    "SELECT taken FROM workspaces_arrangements WHERE device = ?1",
                    [&row],
                    |row| row.get(0),
                )?;
                if taken {
                    return Err(Refusal::conflict(
                        "The engine took a window's workspaces already: it takes them once.",
                    )
                    .into());
                }
                tx.sql().execute(
                    "UPDATE workspaces_arrangements SET taken = 1 WHERE device = ?1",
                    [&row],
                )?;
                Ok(model::take(list, take.workspaces, &facts, seed)?)
            },
        )
        .await
        .map(|()| Done {})
    }
}
