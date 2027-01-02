//! Read, query, stream, media and visual handlers of [`Agents`].

use super::params::{
    Attach, Defaults, FITTING, Fitting, ImageData, LAYING_OUT, LayOut, LinkVisual, OneCrew,
    OneHarness, OneImage, OneSubagent, OneThread, OneVisual, PreviewVisual, Previewed, SHOWN,
    ShowVisual, Since, VisualLink, VisualPage, WriteAsk, Written,
};
use crate::changes::{ChangesAsk, TurnChanges};
use crate::entries::{EntriesAsk, TaskEntries};
use crate::images::Images;
use crate::model::{
    AccountUse, CrewView, Fit, Image, Listing, SubagentView, ThreadList, ThreadView, VisualId,
};
use crate::search::{Found, SearchAsk};
use crate::sending::{Target, fresh};
use crate::starters::Reader;
use crate::upload::{Came, Upload};
use crate::visuals::{Inlined, Visuals};
use crate::{
    Agents, GONE, arcs, aside, cards, changes, counts, decisions, effects, elsewhere, entries,
    images, kept, listing, marks, model, pages, queued, rings, rules, search, standing, starters,
    store, talk, upload, visual_page, visuals, wakes,
};
use banda_bytes::Issued;
use banda_kernel::{AgentId, Call, Error, Nothing, Participant, Refusal, Right};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

impl Agents {
    pub(crate) async fn tasks(&self, call: Call, listing: Listing) -> Result<ThreadList, Refusal> {
        let (author, by) = marks::caller(&call);
        let short = cards::asked_short(&listing)?;
        let whole = !short && !listing.waits;
        let doing = self.live.doings().now(call.project().id());
        // Cut after: the cards leave the archived out first, `waits` all but those that wait.
        let read = listing.limit.filter(|_| whole);
        // One Task's row or card reads that Task alone.
        let (only, rings) = (listing.task, self.rings());
        let reader = Reader::of(&call).await;
        // What a Person who reads it may do with each Task (P1-11), by the
        // right its commands ask; an Agent reads none.
        let manages = match call.participant() {
            Participant::Person(_) => Some(call.allowed(Right::Manage).await.is_ok()),
            _ => None,
        };
        let here = call.project().clone();
        let listed = move |sql: &_| {
            let mut threads = listing::listed(sql, &doing, (only, read), (by, reader, rings))?;
            starters::say_whose(sql, &here, by.person, &mut threads)?;
            let went = if only.is_some_and(|_| !short) {
                Vec::new()
            } else {
                store::left(sql)?
            };
            let asked = cards::asked(sql, &listing, author.agent())?;
            let unread = arcs::unread(sql, &here, reader, queued::waiting_by(sql)?)?;
            let arcs = (unread, reader.person());
            let arc = wakes::reading(sql, author.agent())?;
            // Who wrote is asked only where its reader may close (#3425).
            let closes = manages == Some(true) && !short;
            let shared = rings::shared_of(sql, if closes { &threads[..] } else { &[] })?;
            Ok((threads, went, arcs, asked, (arc, shared)))
        };
        let (at, (mut threads, went, arcs, asked, (arc, shared))) =
            call.project().view(listed).await?;
        let mut cards = Vec::new();
        if short {
            let taken = std::mem::take(&mut threads);
            cards = self.cards_of(&call, &taken, asked).into_cards();
        } else {
            let now = banda_kernel::now_ms();
            let holds = self.holds();
            for thread in &mut threads {
                thread.stands = Some(standing::stands(thread, now, holds));
                let others = shared.contains(&thread.thread.id);
                thread.can = manages.map(|manages| thread.can(manages, others));
                thread.manages = manages;
            }
            threads.retain(|thread| !listing.waits || counts::for_person(thread.stands));
        }
        let list = cards::list(&call, &listing, at, threads, went, arcs, (cards, asked)).await;
        wakes::shown(&call, arc, &list).await;
        Ok(list)
    }

    pub(crate) async fn decisions(
        &self,
        call: Call,
        ask: decisions::DecisionsAsk,
    ) -> Result<decisions::Decisions, Refusal> {
        decisions::read(&call, ask).await
    }

    pub(crate) async fn inbound(
        &self,
        call: Call,
        _: Nothing,
    ) -> Result<elsewhere::Inbounds, Refusal> {
        elsewhere::inbound(&call).await
    }

    pub(crate) async fn set_inbound(
        &self,
        call: Call,
        set: elsewhere::SetInbound,
    ) -> Result<(), Refusal> {
        let elsewhere::SetInbound { project, says } = set;
        call.command(move |tx| store::set_inbound(tx.sql(), project, says))
            .await
    }

    pub(crate) async fn cards(
        &self,
        call: Call,
        of: cards::CardsOf,
    ) -> Result<cards::Cards, Refusal> {
        elsewhere::reads_cards(&call).await?;
        let doing = self.live.doings().now(call.project().id());
        let (_, by) = marks::caller(&call);
        let (reader, rings) = (Reader::of(&call).await, self.rings());
        // An Agent of another Project is shown no copy of an Arc's
        // conversation, a fork or a side chat (`arc_talk::as_across`), and
        // of the Arc's own card what finds it. Its Person is shown each whole.
        let here = call.project().id();
        let across =
            elsewhere::from_elsewhere(&call, None).is_ok() && call.delivered_from() != Some(here);
        // One Task named is read alone.
        let listed = move |sql: &_| {
            let mut threads = listing::listed(sql, &doing, (of.task, None), (by, reader, rings))?;
            let mut arcs = Default::default();
            if across {
                arcs = store::arc_talk::as_across(sql, &mut threads)?;
            }
            Ok((threads, arcs))
        };
        let (_, (threads, arcs)) = call.project().view(listed).await?;
        let mut cards = self.cards_of(&call, &threads, of);
        cards.only_to_find(&arcs);
        // Read from another machine, each says this one.
        if call.delivered_from_machine().is_some() {
            cards.on(self.machine_named());
        }
        Ok(cards)
    }

    /// `threads` of the call's Project as its short cards, as they stand now (`cards::of`).
    fn cards_of(
        &self,
        call: &Call,
        threads: &[model::ListedThread],
        asked: cards::CardsOf,
    ) -> cards::Cards {
        let holds = self.holds();
        let at = (banda_kernel::now_ms(), holds);
        cards::of(call.project(), threads, at, asked)
    }

    pub(crate) async fn task(
        &self,
        call: Call,
        ask: pages::TaskAsk,
    ) -> Result<ThreadView, Refusal> {
        if ask.entry.is_some() && (ask.latest.is_some() || ask.before.is_some()) {
            return Err(Refusal::invalid(
                "`entry` reads one entry and `latest` a page: give one of them.",
            ));
        }
        let thread = ask.thread;
        let opens = ask.opens();
        let (at, found) = call
            .project()
            .view(move |sql| pages::view(sql, &ask))
            .await?;
        let view = found.ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        if opens {
            let offers = (thread, view.offer.cli.clone());
            self.look_at_offer(&call, view.thread.harness.clone(), Some(offers));
        }
        Ok(ThreadView { at, ..view })
    }

    pub(crate) async fn told(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<String, Refusal> {
        if call.allowed(Right::Write).await.is_err() {
            return Err(Refusal::forbidden(
                "What a Task's session was told is for those who work here.",
            ));
        }
        let (_, text) = call
            .project()
            .view(move |sql| store::told_text(sql, thread))
            .await?;
        text.ok_or_else(|| Refusal::not_found("No session of this Task opened with Banda yet."))
    }

    pub(crate) async fn entries(
        &self,
        call: Call,
        ask: EntriesAsk,
    ) -> Result<TaskEntries, Refusal> {
        match talk::other(&call, ask.project) {
            Some(to) => entries::across(&call, to, "entries_for", ask).await,
            None => entries::read(call.project(), ask.task, ask.before, ask.entry).await,
        }
    }

    pub(crate) async fn entries_for(
        &self,
        call: Call,
        ask: EntriesAsk,
    ) -> Result<TaskEntries, Refusal> {
        entries::for_arc(&call, ask).await
    }

    pub(crate) async fn subagent(
        &self,
        call: Call,
        OneSubagent { subagent }: OneSubagent,
    ) -> Result<SubagentView, Refusal> {
        let (at, found) = call
            .project()
            .view(move |sql| {
                let Some((thread, lane)) = store::subagent(sql, subagent)? else {
                    return Ok(None);
                };
                Ok(Some(SubagentView {
                    at: 0,
                    thread,
                    subagent: lane,
                    items: store::lane_items(sql, subagent)?,
                    subagents: store::children(sql, subagent)?,
                }))
            })
            .await?;
        let view = found.ok_or_else(|| Refusal::not_found("There is no such sub-agent."))?;
        Ok(SubagentView { at, ..view })
    }

    pub(crate) async fn crew(
        &self,
        call: Call,
        OneCrew { crew }: OneCrew,
    ) -> Result<CrewView, Refusal> {
        let (at, found) = call
            .project()
            .view(move |sql| {
                let Some((thread, kept)) = store::crew(sql, crew)? else {
                    return Ok(None);
                };
                Ok(Some(CrewView {
                    at: 0,
                    thread,
                    crew: kept,
                    items: store::crew_items(sql, crew)?,
                }))
            })
            .await?;
        let view = found.ok_or_else(|| Refusal::not_found("There is no such Crew."))?;
        Ok(CrewView { at, ..view })
    }

    pub(crate) async fn changes(
        &self,
        call: Call,
        ChangesAsk { thread, turn }: ChangesAsk,
    ) -> Result<TurnChanges, Refusal> {
        let (at, found) = call
            .project()
            .view(move |sql| {
                let Some(summary) = store::thread(sql, thread)? else {
                    return Ok(None);
                };
                let items = store::items(sql, thread)?;
                let edits = store::edits(sql, thread)?;
                let turns = store::turns(sql, thread)?;
                let changed = changes::changes(&items, &edits, &turns, turn);
                Ok(Some((summary.copy, changed)))
            })
            .await?;
        let (copy, (turns, mut files)) =
            found.ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        // A file in the folder the Task works in is named from there, as
        // git names it: its Copy's (ADR 0145), else its Project's, whatever
        // Copy the caller works in. One elsewhere, as the Project's own
        // beside a Copy, or in a Copy removed since, keeps its whole path,
        // which no other folder's name could be mistaken for.
        let project = call.project();
        let folder = match &copy {
            Some(copy) => project.in_copy(copy).ok().map(|there| there.folder()),
            None => Some(project.own_folder()),
        };
        for file in &mut files {
            let path = std::path::Path::new(&file.path);
            if let Some(inside) = folder.as_ref().and_then(|it| path.strip_prefix(it).ok()) {
                file.path = inside.to_string_lossy().replace('\\', "/");
            }
        }
        Ok(TurnChanges { at, turns, files })
    }

    pub(crate) async fn search(&self, call: Call, ask: SearchAsk) -> Result<Vec<Found>, Refusal> {
        match talk::other(&call, ask.project) {
            Some(to) => entries::across(&call, to, "search_for", ask).await,
            None => search::here(&call, ask, true).await,
        }
    }

    pub(crate) async fn search_for(
        &self,
        call: Call,
        ask: SearchAsk,
    ) -> Result<Vec<Found>, Refusal> {
        search::for_arc(&call, ask).await
    }

    pub(crate) async fn write(
        &self,
        call: Call,
        WriteAsk {
            thread,
            harness,
            prompt,
        }: WriteAsk,
    ) -> Result<banda_kernel::Stream, Refusal> {
        // A Task's run works where its Task does, in a Copy or not: the
        // Copy it names, or none, as `Some`.
        let (harness, settings, task) = match self.target(&call, thread, harness).await? {
            Target::Thread(thread) => {
                let found = call
                    .project()
                    .read(move |sql| {
                        let Some(summary) = store::thread(sql, thread)? else {
                            return Ok(None);
                        };
                        let settings = store::settings(sql, thread)?;
                        Ok(Some((summary.harness, settings, Some(summary.copy))))
                    })
                    .await?;
                found.ok_or_else(|| Refusal::not_found("There is no such Task."))?
            }
            // As a new Thread on it starts.
            Target::New(harness, start, _) => {
                let on = harness.clone();
                let fence = call.project().environment().fence();
                let (settings, _) = call
                    .project()
                    .read(move |sql| fresh(sql, &on, &start, &fence))
                    .await?;
                (harness, settings, None)
            }
        };
        if harness.is_empty() {
            return Err(Refusal::conflict(GONE));
        }
        let connection = (self.running(call.project(), &harness, call.person())).await?;
        // Where the Task works, its Copy's folder or its Project's; a run
        // of no Task, where it is asked from, as in the Copy whose commit
        // the git App writes.
        let folder = match task {
            Some(copy) => effects::works_in(call.project(), copy.as_deref()).await?,
            None => call.project().clone(),
        }
        .folder();
        let (say, heard) = tokio::sync::mpsc::channel(1);
        let told = effects::ran::told(&self.harnesses, call.project(), thread);
        // Let go, the stream stops the run: its turn and its session.
        tokio::spawn(async move {
            let (on, let_go) = (aside::Model::Thread, say.closed());
            let ran = aside::write(connection, &folder, &settings, on, prompt, told, let_go).await;
            let written = match ran {
                Ok(text) => Written::Reply { text },
                Err(refusal) => Written::Refused { refusal },
            };
            if let Ok(piece) = serde_json::to_value(written) {
                let _ = say.send(piece).await;
            }
        });
        Ok(heard)
    }

    pub(crate) async fn touching(
        &self,
        call: Call,
        _: Nothing,
    ) -> Result<banda_kernel::Stream, Refusal> {
        Ok(self.live.touches().hear(call.project().id()))
    }

    pub(crate) async fn doing(
        &self,
        call: Call,
        _: Nothing,
    ) -> Result<banda_kernel::Stream, Refusal> {
        Ok(self.live.doings().hear(call.project().id()))
    }

    pub(crate) async fn defaults(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<Defaults, Refusal> {
        let start = self.new_start(&harness)?;
        self.look_at_offer(&call, harness.clone(), None);
        let fence = call.project().environment().fence();
        // What the composer shows is what the new Thread gets.
        let (at, (settings, offer)) = call
            .project()
            .view(move |sql| fresh(sql, &harness, &start, &fence))
            .await?;
        Ok(Defaults {
            at,
            settings,
            offer,
        })
    }

    pub(crate) async fn accounts(
        &self,
        call: Call,
        Since { since }: Since,
    ) -> Result<Vec<AccountUse>, Refusal> {
        let uses = call
            .project()
            .read(move |sql| store::account_uses(sql, since));
        Ok(uses.await?)
    }

    pub(crate) async fn upload(&self, call: Call, ask: Upload) -> Result<Issued, Refusal> {
        upload::ticket(&self.bytes, &call, ask).await
    }

    pub(crate) async fn attach(
        &self,
        call: Call,
        Attach {
            mime,
            data,
            bytes,
            name,
        }: Attach,
    ) -> Result<Image, Refusal> {
        // Refused before bytes sent up are taken, so they are not lost.
        rules::message::may_carry_kind(&mime)?;
        let (image, bytes) = match upload::sent(&self.bytes, &call, data, bytes).await? {
            Came::Up(bytes) => images::prepared(mime, bytes, name)?,
            Came::Base64(data) => images::prepare(mime, &data, name)?,
        };
        let project = call.project();
        let images = Images::of(project.data());
        // The file first: a row never names bytes that are not
        // there. A file left without a row goes with the sweep.
        images.keep(image.id, bytes).await.map_err(Error::from)?;
        let author = call.participant();
        let kept = call
            .command(move |tx| {
                store::attach_image(tx.sql(), &image, author, tx.now())?;
                Ok(image)
            })
            .await;
        tokio::spawn(images::sweep(project.clone(), images));
        kept
    }

    pub(crate) async fn keep(&self, call: Call, ask: kept::Keep) -> Result<kept::Kept, Refusal> {
        self.bytes.keep(call, ask).await
    }

    pub(crate) async fn image(&self, call: Call, asked: OneImage) -> Result<ImageData, Refusal> {
        let (OneImage { image, token }, project) = (asked, call.project());
        let gone = || Refusal::not_found("There is no such image.");
        let mime = project.read(move |sql| store::image_kind(sql, image));
        let mime = mime.await?.ok_or_else(gone)?;
        let images = Images::of(project.data());
        if let Some(kind) = rules::message::image_kind_of(&mime).filter(|_| token == Some(true)) {
            return upload::down(&self.bytes, &call, images.path(image), kind).await;
        }
        let bytes = images.read(image).await.map_err(|_| gone())?;
        Ok(ImageData {
            mime,
            data: Some(BASE64.encode(bytes)),
            token: None,
        })
    }

    pub(crate) async fn suggest_title(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<String, Refusal> {
        self.title_for(call.project(), thread).await
    }

    pub(crate) async fn show_visual_as(
        &self,
        call: Call,
        agent: AgentId,
        params: ShowVisual,
    ) -> Result<String, Refusal> {
        let ShowVisual {
            html,
            title,
            height,
        } = params;
        let (title, asked) = visuals::may_show(&html, &title, height)?;
        let Inlined { html, unread } = visuals::inlined(html).await.map_err(Error::from)?;
        if !unread.is_empty() {
            return Err(Refusal::invalid(format!(
                "These images did not go into the page: {}.",
                unread.join("; ")
            )));
        }
        // The page is laid out at each width the Thread may be, so its
        // frame is as tall as it will be before it loads: by the machine's
        // browser, where it is set up. Where it is not, or with none in a
        // few seconds, the frame takes the Agent's height, or with none
        // the lowest, and grows to fit the page as it loads: a hint holds
        // no show up for long, and sets nothing up.
        let dressed = visual_page::dressed(&html);
        let fitting = Fitting {
            html: &dressed,
            widths: &visuals::FIT_WIDTHS,
        };
        let heights: Vec<Fit> = (self.lays)
            .ask("heights", &fitting, FITTING, None)
            .await
            .inspect_err(|refusal| tracing::debug!(%refusal.message, "no heights for a Visual"))
            .unwrap_or_default();
        let height = asked.unwrap_or_else(|| visuals::height_at(&heights, visuals::WIDTH));
        let visual = VisualId::new();
        let project = call.project();
        let visuals = Visuals::of(project.data());
        // The file first: an item never names a page that is not there.
        visuals.keep(visual, html).await.map_err(Error::from)?;
        let shown = call
            .command(move |tx| visuals::show(tx, agent, visual, title, height, heights))
            .await;
        if shown.is_err() {
            visuals.forget(visual).await;
        }
        tokio::spawn(visuals::sweep_unnamed(project.clone(), visuals));
        shown.map(|()| SHOWN.to_owned())
    }

    pub(crate) async fn preview_visual(
        &self,
        call: Call,
        params: PreviewVisual,
    ) -> Result<Previewed, Refusal> {
        let PreviewVisual {
            html,
            width,
            appearance,
        } = params;
        visuals::may_lay_out(&html)?;
        let Inlined { html, unread } = visuals::inlined(html).await.map_err(Error::from)?;
        let width = width
            .unwrap_or(visuals::WIDTH)
            .clamp(visuals::NARROWEST, visuals::WIDEST);
        let dressed = visual_page::dressed(&html);
        let asked = LayOut {
            html: &dressed,
            width,
            appearance,
        };
        let mut previewed: Previewed = (self.lays)
            .ask("lay_out", &asked, LAYING_OUT, Some(call))
            .await?;
        previewed.unread_images = unread;
        Ok(previewed)
    }

    pub(crate) async fn visual(
        &self,
        call: Call,
        OneVisual { visual }: OneVisual,
    ) -> Result<VisualPage, Refusal> {
        let html = Visuals::of(call.project().data())
            .read(visual)
            .await
            .map_err(|_| Refusal::not_found("There is no such Visual."))?;
        Ok(VisualPage { html })
    }

    pub(crate) async fn visual_link(
        &self,
        call: Call,
        LinkVisual { visual, dressed }: LinkVisual,
    ) -> Result<VisualLink, Refusal> {
        let path = Visuals::of(call.project().data()).path(visual);
        let dressed = dressed == Some(true);
        let dress = dressed.then(|| banda_bytes::Dress {
            put: visual_page::dressed,
            policy: visual_page::dressed_policy(),
        });
        let issued = self.bytes.page(&call, path, dress).await;
        let issued = issued.map_err(|refusal| match refusal.code {
            banda_kernel::Code::NotFound => Refusal::not_found("There is no such Visual."),
            _ => refusal,
        })?;
        Ok(VisualLink {
            token: issued.token,
            until: issued.until,
            dressed,
        })
    }
}
