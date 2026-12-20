---
status: accepted
date: 2026-12-20
---

# An Arc reads what its Tasks do, and tells by itself only what its Person chose

_It serves [what we build](../what-we-build.md), principle 1 (three actors:
the Person, the Agent and the machine), principle 5 (a network with no
centre) and principle 8 (built for one Person first), and story 1 (one
Banda on every machine). It is the Arc line of 1.0 (#2748, `track:arc`).
It amends [ADR 0185](0185-arc-is-a-kind-of-task-one-made-at-once-more-by-the-persons-gesture-free-as-any-trusted-agent.md),
decisions 5, 6 and 8._

On 2026-12-20 the Arc's goal ran on two machines with a real Harness
(#2748). An Arc was woken six times out of six because a Task of another
Project ended its turn. Each time it could not read that Task, and sent
the Person to open it (#4582). Today a wake tells the Arc *that*
something happened and never *what*, and every turn that ends wakes it.

Roma answered the question on #4582 in two steps:

- First, in his words: «не уверен вообще, что надо, чтобы в Arc
  приходило, что таск закончен… чтобы постоянно этот стрим не шел в
  Arc, а вообще просто дать возможность Arc прочитать, что происходит».
- Then, to central's Question with the pictures of three variants: «Одна
  строка, выбор из трёх».

This ADR writes both down. Roma accepted it on 2026-12-20: «Принять», to central's Question that named the read right (which Projects, whose Tasks, what, read only), the row's three answers, and how a goal moves. Central and the Arc lead chose the rest
below, and each such choice says so.

## Decision

1. **An Arc reads the Tasks of the Projects it hears.** Its Agent may
   `read` a Task of another Project (`agents.entries`), on any of its
   Person's machines, when all of these hold:
   - **Which Projects:** the Arc hears that Project (ADR 0185,
     decision 7): every one by default, or those it names. The main Arc
     hears all (ADR 0187).
   - **Trust:** the Person trusts both the Arc's Project and the
     Project read. Neither Person holds or refuses the other's words by
     name (`elsewhere::named_out`, #3518). A Project that is not trusted
     gives the Arc no words.
   - **Whose Tasks:** those its Person may read there, and no further.
     On a machine they share with others, a Task its Person may not read
     stays closed to their Arc. A Task several Persons write in reads as
     its Person would read it. The Arc gets nothing more than its Person
     could see by opening that Project.
   - **What:** the page `read` gives in its own Project. That is the
     Task's messages and replies, whole; each call by its title and how
     it stands; and how its turns stand. One entry may be read whole when
     it is a message or a reply. A call's printed output (`entry` of a
     call) stays in its Project. A command can print what the Project
     holds, and the Arc that needs it asks the Task (`send`).
   - **Read only:** it writes nothing there, answers no Question (ADR
     0185, decision 5, and ADR 0191 stand), and leaves a Task's seen and
     unread marks as they were.

   This amends decision 5, "it gets no right another Agent of its
   Project lacks". An Arc may read across the Projects it hears; another
   Agent may not. An Arc is still no power to write, only a place that
   reads.

2. **What the Arc tells by itself is one setting of its Person's:
   `[arc] tells`.** It is one key in the `agents.toml` of the Arc's
   machine, where `[arc] turns-a-day` is. It is drawn as one row, "Your
   Arc tells you by itself", in Settings → Agents (Roma's choice). Its
   three answers:

   | Value | The row says | A turn of the Arc opens by itself for |
   |---|---|---|
   | `needs` (default) | What needs me | a Task that asks; that waits for its Person on a step of its Plan; whose turn failed; an account that passes `[limits] warn`; and a catch-up of these |
   | `all` | Everything that happens | all of the above, and a Task whose turn ended, and one that woke from Later: decision 6 of ADR 0185 as it stood |
   | `asked` | Nothing, only when I ask | nothing: no wake, no catch-up turn, no limit line in the Arc |

   This amends decision 6, which woke the Arc for every turn that ends,
   and decides its part of decision 8, "which of decision 6's facts wake
   it", which was never built.

   - **One owner.** The Arc's engine reads the key (`sending.rs`) and
     drops a cause the value leaves out, beside the day's bound
     (`wakes::woken`). A catch-up counts only the causes the value lets
     in. A cause left out is kept as told all the same, so turning it on
     later tells of the next fact, not of the ones that passed.
   - **Under `asked`** the row's words stay true. The limit still shows
     where it shows today: the bar's limits widget turns its warning
     colour at `[limits] warn`, apart from the Arc. A wait the Arc set
     itself still opens its turn: a `wait` on a Task, a time. That keeps
     decision 8 for news it waits on, since it follows what the Person
     asked of it.
   - **No finer list** (central's choice). A list of causes in the file,
     with the row writing one of three sets over it, would need new code
     in the contract's `controlOf` for one row. Someone who wants a mix
     can ask for it, and it comes as another value.

3. **What moves a goal the Arc leads, under `needs`.** Two roads exist
   already, and neither goes through a wake:
   - A Task the Arc asked answers back by itself (ADR 0019, ADR 0166):
     when the turn it asked for ends, the last reply comes to the Arc as
     a message, across Projects and machines. Today such a Task also
     wakes the Arc as its turn ends: no one known wrote in it, so it
     rings its owner (`rings.rs`, #4574). Under `needs` that second word
     goes, and the answer stays.
   - A Task the Arc follows, it waits on (`wait`, ADR 0166, decision 5):
     as that Task's turn ends, the Arc's turn opens with the start of the
     last reply.

   One case is left to the Arc. Its Person answers a Task's Question from
   the Arc, and that Task goes on. If the Arc should hear how it ends, it
   calls `wait` on it, as the Arc's skill says. **That is the Arc's
   choice, not a guarantee.** An Arc that does not wait hears nothing of
   that Task's end under `needs`. Its Person sees the Task in the bar, and
   the Arc reads it when asked (decision 1).

## What is not decided here

- **How the read reaches another machine.** It goes by the road a card
  takes (`read_everywhere`, ADR 0166), or a call delivered to the Task's
  Project. That is the slice's design, in its note. A machine whose
  engine is older refuses, and the Arc is told which machine.
- **A read by any trusted Agent.** Not chosen: Roma asked for the Arc. A
  wider read is a later ADR, if one is asked for.
- **What the Arc says when woken.** Banda's line stays as it is (#4581);
  the Arc reads what it needs before it speaks.

## Slices

1. **The setting** (`[arc] tells`, its row, the filter in
   `wakes::woken` and in the catch-up), with its tests.
2. **The read across Projects** (decision 1), with `/code-review high`:
   the right, its refusals, and a check that holds each limit above.
3. **The Arc's skill:** read before it speaks, and `wait` on a Task whose
   Question its Person answered from the Arc.

## Checks that hold it

- An agents test for each value of `[arc] tells`: which causes open the
  Arc's turn, and that a catch-up counts only those.
- An agents test for each refusal of decision 1: a Project not heard, not
  trusted, or named out; a Task its Person may not read; a call's printed
  output; a write.
- The settings schema's test, which draws `[arc] tells` as a choice row
  with the three words.
