//! Command handlers of [`Agents`]: turns, questions, switches, Arcs and moves.

use super::params::{
    Configure, DeleteThread, Edit, Forked, GoOn, OneThread, OneTurn, Rename, Sent, Switch,
};
use crate::issues::AnswerIssue;
use crate::laters::{LaterAsk, WakeAsk};
use crate::live::Hold;
use crate::marks::{ArchiveAsk, PinAsk};
use crate::model::{Opener, PostAgain};
use crate::moving::MoveTo;
use crate::queue::{retry, stop, turn_of};
use crate::rewinding::{fork, rewind, rewinds_to};
use crate::sending::{Message, Send, Target, send};
use crate::to_machine::{
    Keeps, Leave, MovedOn, OneMove, Packed, Piece, PieceAsk, TakePiece, Unpack, Unpacked,
};
use crate::to_project::MoveThread;
use crate::{
    Agents, arcs, deleting, divider, elsewhere, full_access, handing, held, issues, laters, marks,
    memory, model, moving, own_asks, points, questions, queue, reactions, rewinding, rings, rules,
    sending, sent, store, switch_asks, switching, talk, task_copies, titles, to_machine,
    to_project, waits, wakes, writer,
};
use banda_kernel::{Call, Nothing, Participant, Refusal, Right, Tx};

impl Agents {
    pub(crate) async fn asked(
        &self,
        call: Call,
        asked: elsewhere::Asked,
    ) -> Result<sent::Arrived, Refusal> {
        let on = self.machine_named();
        let Some(elsewhere::StartIn { harness }) = asked.start.clone() else {
            return elsewhere::asked(call, asked, on, None).await;
        };
        // A Task an Arc of another Project starts here (#4670): on the
        // Harness it names, as a Task here starts, in a Copy where this
        // Project starts its Tasks in one.
        let person = elsewhere::starts_for(&call, &asked).await?;
        let mut target = self.target(&call, None, Some(harness)).await?;
        let made = task_copies::make(&call, &mut target, None, &asked.text).await?;
        let Target::New(harness, start, _) = target else {
            return Err(Refusal::internal());
        };
        let project = call.project().clone();
        let new = elsewhere::New {
            person,
            harness,
            start,
        };
        let arrived = elsewhere::asked(call, asked, on, Some(new)).await;
        task_copies::settle(&project, made).await;
        arrived
    }

    pub(crate) async fn answered(
        &self,
        call: Call,
        answered: elsewhere::Answered,
    ) -> Result<(), Refusal> {
        elsewhere::answered(call, answered, self.machine_named()).await
    }

    pub(crate) async fn send_here(&self, call: Call, params: Send) -> Result<Sent, Refusal> {
        let Send {
            thread,
            project: _,
            harness,
            text,
            images,
            settings,
            steer,
            from: written,
            copy,
            arc,
            replies,
            discusses,
            draft,
            asked,
        } = params;
        let mut target = self.target(&call, thread, harness).await?;
        let author = call.participant();
        if settings.is_some() {
            rules::message::may_choose(author)?;
        }
        // A new Task has no message to answer, and no Copy is made for it.
        if let (Target::New(..), Some(_)) = (&target, replies) {
            return Err(Refusal::invalid(queue::NOT_A_REPLY));
        }
        let written = rules::message::written_from(author, written);
        let message = Message { text, images };
        let fence = call.project().environment().fence();
        let project = call.project().clone();
        let starts_arc = arc.is_some();
        let (live, here) = (self.live.clone(), project.id());
        if let Target::New(.., starts) = &mut target {
            *starts = arc.map(|arc| Box::new((arc, project.clone())));
        }
        let made = task_copies::make(&call, &mut target, copy, &message.text).await?;
        let sent = call
            .command(move |tx| {
                // An Agent writes from its Thread, which waits for the answer.
                let by = match author {
                    Participant::Agent(agent) => Some(talk::By::of(tx, agent, Opener::Asked)?),
                    Participant::Person(_) | Participant::Machine(_) => None,
                };
                let links = queue::Links {
                    replies,
                    discusses,
                    draft,
                    ..Default::default()
                };
                // Its no goes first, with it or not at all (#4071).
                sending::says_no(tx, &live, author, here, thread.zip(asked))?;
                let how = (settings, steer, links);
                let sent = send(tx, author, target, message, how, by, &fence)?;
                if let (Some(item), Some(written)) = (sent.item, &written) {
                    store::keep_written_from(tx.sql(), item, written)?;
                }
                Ok(sent)
            })
            .await;
        // What a fact wakes is read again for the next.
        if starts_arc && sent.is_ok() {
            self.arcs.forget();
        }
        task_copies::settle(&project, made).await;
        sent
    }

    pub(crate) async fn edit(&self, call: Call, Edit { turn, text }: Edit) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| queue::edit(tx, author, turn, text))
            .await
    }

    pub(crate) async fn withdraw(
        &self,
        call: Call,
        OneTurn { turn }: OneTurn,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| queue::withdraw(tx, author, turn))
            .await
    }

    pub(crate) async fn steer(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| queue::send_now(tx, author, turn))
            .await
    }

    pub(crate) async fn resume(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            store::thread(tx.sql(), thread)?
                .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
            marks::open(tx.sql(), thread)?;
            writer::resume(tx, author, thread)
        })
        .await
    }

    pub(crate) async fn configure(
        &self,
        call: Call,
        Configure { thread, settings }: Configure,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        let fence = call.project().environment().fence();
        call.command(move |tx| {
            store::thread(tx.sql(), thread)?
                .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
            full_access::configure(tx, author, thread, settings, &fence, None)
        })
        .await
    }

    pub(crate) async fn stop(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| stop(tx, author, turn)).await
    }

    pub(crate) async fn fork(
        &self,
        call: Call,
        OneTurn { turn }: OneTurn,
    ) -> Result<Forked, Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            let forked = fork(tx, author, turn)?;
            divider::forked(tx.sql(), forked.thread)?;
            Ok(forked)
        })
        .await
    }

    pub(crate) async fn side_chat(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<Forked, Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            marks::open(tx.sql(), thread)?;
            rewinding::side_chat(tx, author, thread)
        })
        .await
    }

    pub(crate) async fn rewind(
        &self,
        call: Call,
        OneTurn { turn }: OneTurn,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            let thread = rewind(tx, author, turn)?;
            marks::open(tx.sql(), thread)?;
            divider::rewound(tx.sql(), thread)?;
            marks::rewound(thread, tx.sql())
        })
        .await
    }

    pub(crate) async fn may_rewind(
        &self,
        call: Call,
        OneTurn { turn }: OneTurn,
    ) -> Result<(), Refusal> {
        // Asked before its files go back: a closed Task is not cut back.
        let may = move |sql: &_| marks::open(sql, rewinds_to(sql, turn)?.0);
        call.project().read(may).await?;
        Ok(())
    }

    pub(crate) async fn retry(
        &self,
        call: Call,
        OneTurn { turn }: OneTurn,
    ) -> Result<Option<Sent>, Refusal> {
        let author = call.participant();
        call.command(move |tx| retry(tx, author, turn)).await
    }

    pub(crate) async fn answer(
        &self,
        call: Call,
        params: questions::Answer,
    ) -> Result<(), Refusal> {
        let questions::Answer {
            item,
            choice,
            values,
            post: _,
        } = params;
        let author = call.participant();
        let here = call.project().id();
        let (live, harnesses) = (self.live.clone(), self.harnesses.clone());
        call.command(move |tx| {
            let answered = questions::answer(tx, &live, author, item, choice.clone(), values)?;
            // The engine's own: an Agent's ask (ADR 0191), a move's (#2866)
            // and a held message's (ADR 0166).
            own_asks::decided(tx, author, item, &answered)?;
            points::tell(tx, here, item)?;
            switch_asks::decided(tx, &harnesses, author, item, answered)?;
            held::decided(tx, item, &choice)
        })
        .await
    }

    pub(crate) async fn post(&self, _: Call, _: PostAgain) -> Result<(), Refusal> {
        Err(Refusal::invalid(
            "Banda no longer posts an answer on its page.",
        ))
    }

    pub(crate) async fn later(&self, call: Call, ask: LaterAsk) -> Result<(), Refusal> {
        let caller = marks::caller(&call);
        call.command(move |tx| laters::later(tx, caller, ask)).await
    }

    pub(crate) async fn wake(
        &self,
        call: Call,
        WakeAsk { thread }: WakeAsk,
    ) -> Result<(), Refusal> {
        let caller = marks::caller(&call);
        call.command(move |tx| laters::wake(tx, caller, thread))
            .await
    }

    pub(crate) async fn said(&self, call: Call, said: sent::Noticed) -> Result<(), Refusal> {
        sent::said(call, said).await
    }

    pub(crate) async fn ended(&self, call: Call, ended: elsewhere::Ended) -> Result<(), Refusal> {
        elsewhere::ended(call, ended).await
    }

    pub(crate) async fn archive(&self, call: Call, ask: ArchiveAsk) -> Result<(), Refusal> {
        // The kernel lets an Agent through only in a trusted Project.
        let caller = marks::caller(&call);
        let command = call.command_id()?;
        let (project, thread, close) = (call.project().id(), ask.thread, ask.close);
        call.command(move |tx| rings::archive(tx, caller, ask, command))
            .await?;
        // Closed, its session goes until it is reopened (#3425).
        if close {
            self.live.forget_thread(project, thread).await;
        }
        Ok(())
    }

    pub(crate) async fn unarchive(&self, call: Call, ask: ArchiveAsk) -> Result<(), Refusal> {
        let caller = marks::caller(&call);
        call.command(move |tx| marks::unarchive(tx, caller, ask))
            .await
    }

    pub(crate) async fn stop_waiting(
        &self,
        call: Call,
        ask: waits::StopWaiting,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| waits::stop_waiting(tx, author, ask))
            .await
    }

    pub(crate) async fn pin(&self, call: Call, ask: PinAsk) -> Result<(), Refusal> {
        let caller = marks::caller(&call); // an Agent's, in a trusted Project only
        call.command(move |tx| marks::pin(tx, caller, ask)).await
    }

    pub(crate) async fn delete(&self, call: Call, ask: DeleteThread) -> Result<(), Refusal> {
        let DeleteThread { thread, lose } = ask;
        // The kernel lets an Agent through only in a trusted Project
        // (ADR 0162).
        let author = call.participant();
        // Not while it moves to another Project, nor moves as it goes.
        let _held = (self.live.hold(thread, Hold::Deleting)).map_err(Hold::refused)?;
        let (copy, sides) = call
            .command(move |tx| deleting::delete(tx, author, thread))
            .await?;
        // Its side chats' sessions close before its Copy goes.
        let copy = copy.map(|name| deleting::Leaves { name, lose });
        deleting::let_go(&self.live, call.project(), (thread, sides), copy);
        Ok(())
    }

    pub(crate) async fn rename(
        &self,
        call: Call,
        Rename { thread, title }: Rename,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| titles::rename(tx, author, thread, title))
            .await
    }

    pub(crate) async fn react(&self, call: Call, ask: reactions::React) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| reactions::react(tx, author, ask))
            .await
    }

    pub(crate) async fn wake_arc(&self, call: Call, wake: wakes::ArcWake) -> Result<(), Refusal> {
        wakes::wake(call, wake, self.arc()).await
    }

    pub(crate) async fn warn_arc(
        &self,
        call: Call,
        near: wakes::limits::ArcWarning,
    ) -> Result<(), Refusal> {
        wakes::wake(call, near, self.arc()).await
    }

    pub(crate) async fn arcs(&self, call: Call, _: Nothing) -> Result<Vec<model::ArcOf>, Refusal> {
        wakes::answer(&call).await
    }

    pub(crate) async fn at_turn(
        &self,
        call: Call,
        by: wakes::AtTurnFor,
    ) -> Result<Vec<wakes::AtTurn>, Refusal> {
        wakes::at_turn(&call, by, &self.arcs, self.holds()).await
    }

    pub(crate) async fn goals(
        &self,
        call: Call,
        ask: OneThread,
    ) -> Result<Vec<memory::Goal>, Refusal> {
        memory::listed(&call, ask.thread).await
    }

    pub(crate) async fn make_arc(&self, call: Call, mut ask: arcs::MakeArc) -> Result<(), Refusal> {
        let (author, project, task) = (call.participant(), call.project().clone(), ask.task);
        // A Person makes an Arc with `Trust`; `arcs::make` refuses an Agent.
        if let Participant::Person(_) = author {
            call.allowed(Right::Trust).await?;
            if ask.arc {
                arcs::others_here(&call, &mut ask.others).await;
            }
        }
        let make = move |tx: &mut Tx<'_>| {
            waits::turns_back(tx, task, ask.arc)?;
            match arcs::make(tx, author, &project, ask)? {
                arcs::Changed::Became { first } => {
                    if first {
                        waits::tasks::given(tx, author, task, waits::tasks::TasksOf::Person)?;
                    }
                    memory::became(tx, author, task, project.data())
                }
                arcs::Changed::TurnedBack => {
                    waits::turned_back(tx, author, task)?;
                    memory::turned_back(tx, author, task)
                }
                arcs::Changed::Not => Ok(()),
            }
        };
        call.command(make).await?;
        self.arcs.forget();
        Ok(())
    }

    pub(crate) async fn place_arc(&self, call: Call, ask: arcs::PlaceArc) -> Result<(), Refusal> {
        let (author, by) = marks::caller(&call);
        let project = call.project().clone();
        call.command(move |tx| arcs::put(tx, author, by, &project, ask))
            .await
    }

    pub(crate) async fn hand_on(&self, call: Call, ask: handing::HandOn) -> Result<(), Refusal> {
        handing::hand_on(&call, marks::caller(&call), &self.arcs, ask).await
    }

    pub(crate) async fn switch(
        &self,
        call: Call,
        Switch { thread, harness }: Switch,
    ) -> Result<(), Refusal> {
        let author = switching::by_person(call.participant())?;

        let was = (call.project())
            .read(move |sql| store::thread(sql, thread))
            .await?
            .ok_or_else(|| Refusal::not_found("There is no such Task."))?
            .harness;
        // What it takes on there, from the entry's start, which refuses
        // one that is not on.
        let (start, to) = (self.new_start(&harness)?, self.harness(&harness)?);
        let fence = call.project().environment().fence();
        let arriving = switching::Arriving::of(&self.harnesses, &was, &harness, start, fence);
        call.command(move |tx| switching::switch(tx, author, thread, was, &to, arriving.as_ref()))
            .await
    }

    pub(crate) async fn ask_switch(
        &self,
        call: Call,
        ask: switch_asks::AskSwitch,
    ) -> Result<String, Refusal> {
        let (author, harnesses) = (call.participant(), self.harnesses.clone());
        let to = self.harness(&ask.harness)?;
        call.command(move |tx| switch_asks::ask(tx, &harnesses, author, &to, ask))
            .await?;
        Ok(switch_asks::ASKED.to_owned())
    }

    pub(crate) async fn ask(
        &self,
        call: Call,
        ask: own_asks::AskPerson,
    ) -> Result<String, Refusal> {
        let author = call.participant();
        call.command(move |tx| own_asks::ask(tx, author, ask)).await
    }

    pub(crate) async fn unask(
        &self,
        call: Call,
        unask: own_asks::Unask,
    ) -> Result<String, Refusal> {
        let author = call.participant();
        (call.command(move |tx| own_asks::unask(tx, author, unask))).await
    }

    pub(crate) async fn go_on(
        &self,
        call: Call,
        GoOn {
            turn,
            harness,
            model,
        }: GoOn,
    ) -> Result<Option<Sent>, Refusal> {
        let (author, by) = marks::caller(&call);
        let author = switching::by_person(author)?;
        let (start, to) = (self.new_start(&harness)?, self.harness(&harness)?);
        let fence = call.project().environment().fence();
        let harnesses = self.harnesses.clone();
        call.command(move |tx| {
            let found = turn_of(tx, turn)?;
            let thread = found.thread;
            let turns = store::turns(tx.sql(), thread)?;
            // A stale card must neither wake nor move a Thread whose
            // stopped turn has already gone on.
            if !rules::retry(&turns, turn, found.opener)? {
                return Ok(None);
            }
            let was = (store::thread(tx.sql(), thread)?)
                .ok_or_else(|| Refusal::not_found("There is no such Task."))?
                .harness;
            laters::wake(tx, (author, by), Some(thread))?;
            let its = fence.clone();
            let arriving = switching::Arriving::of(&harnesses, &was, &harness, start, its);
            switching::switch(tx, author, thread, was, &to, arriving.as_ref())?;
            if let Some(model) = model {
                switching::to_model(tx, author, thread, model, &fence)?;
            }
            retry(tx, author, turn)
        })
        .await
    }

    pub(crate) async fn move_task(&self, call: Call, ask: MoveThread) -> Result<(), Refusal> {
        to_project::move_task(&self.live, &self.harnesses, &call, ask).await
    }

    pub(crate) async fn pack_task(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<Packed, Refusal> {
        to_machine::pack(&self.live, &self.harnesses, &call, thread).await
    }

    pub(crate) async fn packed(&self, call: Call, ask: PieceAsk) -> Result<Piece, Refusal> {
        to_machine::packed(&call, ask).await
    }

    pub(crate) async fn take_piece(&self, call: Call, ask: TakePiece) -> Result<(), Refusal> {
        to_machine::take_piece(&call, ask).await
    }

    pub(crate) async fn unpack_task(&self, call: Call, ask: Unpack) -> Result<Unpacked, Refusal> {
        to_machine::unpack(&self.live, &self.harnesses, &call, ask).await
    }

    pub(crate) async fn leave_task(&self, call: Call, ask: Leave) -> Result<(), Refusal> {
        to_machine::leave(&self.live, &call, ask).await
    }

    pub(crate) async fn give_back(&self, call: Call, ask: OneMove) -> Result<(), Refusal> {
        to_machine::give_back(&self.live, &call, ask).await
    }

    pub(crate) async fn move_to(&self, call: Call, ask: MoveTo) -> Result<(), Refusal> {
        moving::ask(&self.moves, &call, ask).await
    }

    pub(crate) async fn may_move_here(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<(), Refusal> {
        let found = call.project().read(move |sql| store::thread(sql, thread));
        let found = found
            .await?
            .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        rules::to_project::moves_here(found.copy.as_deref())
    }

    pub(crate) async fn cancel_move(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<(), Refusal> {
        moving::cancel(&self.moves, &call, thread).await
    }

    pub(crate) async fn moving(
        &self,
        call: Call,
        _: Nothing,
    ) -> Result<banda_kernel::Stream, Refusal> {
        Ok(self.moves.moving(call.project().id()))
    }

    pub(crate) async fn keeps(&self, call: Call, _: Nothing) -> Result<Keeps, Refusal> {
        to_machine::keeps(&call).await
    }

    pub(crate) async fn moved_on(&self, call: Call, ask: MovedOn) -> Result<Option<Sent>, Refusal> {
        let MovedOn { id, text } = ask;
        let thread = to_machine::brought(&call, &id).await?;
        let Some(text) = text else {
            let author = call.participant();
            let goes_on = call.command(move |tx| writer::arrived(tx, author, thread));
            return goes_on.await.map(|()| None);
        };
        // Words come only where they did not land with the Task, from an
        // engine before #4779 (grace: drop once every machine runs a
        // Stable that lands them). They let the queue go themselves,
        // before they wait in it (`queue::post`): in one write, so a stop
        // loses neither.
        let send = serde_json::json!({ "thread": thread, "text": text });
        let send = serde_json::from_value(send).map_err(|_| Refusal::internal())?;
        self.send(call, send).await.map(Some)
    }

    pub(crate) async fn answer_issue(
        &self,
        call: Call,
        answer: AnswerIssue,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| issues::answer(tx, author, answer))
            .await
    }
}
