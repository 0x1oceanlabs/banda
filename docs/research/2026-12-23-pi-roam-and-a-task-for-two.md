# Two people and one Agent in a Task

**Research · 2026-12-23.** A direction for the team work in
[what we build](../what-we-build.md), principles 1, 7 and 8. This note
leaves the [current tracks](../now.md) and their scope unchanged.

Roma wants a second opinion while his Agent works. Anna opens the Task on
her phone. She sees the proposed change and asks Roma why they need a new
queue. They agree to reuse the existing one. Roma sends that decision to
the Agent once. Both see the result and can tell who asked for it.

**Try the conversation first.** Start with two people who already have
access. Can they reach a decision in the Task without interrupting the
Agent, then tell exactly which words reached its Harness? Inviting Anna
to just that Task on a machine she has never joined is a separate question.

## What Pi Roam does

We read [Pi Roam 1.11.0][roam] at commit
`47d23946e158de9b983627774f027b2cebd39bb3`. Its [server][base] owns the
shared objects and routes calls and subscriptions over Chord. A separate
worker for each session keeps its own store. Durable keeps the conversation
and queued inputs. A browser can reach the server directly or through
[Radius][radius]. Two browsers can leave and return to the same work.

Three choices matter for the story.

- **Who is here.** A person holding the session open on two devices counts
  once. Losing the last connection removes them from the list. Losing access
  also ends a live subscription. Someone entitled to send can be offline,
  so the list of people here cannot tell you who may read a message later.
- **Who hears it.** In [chat mode][chat] each sender chooses people or Pi.
  A message to people appears immediately and starts no run. Mentioning
  the session's own agent addresses it. The next input to Pi also carries
  up to 100 pending chat messages with their authors, even when someone
  else sends that input. Two concurrent inputs can carry the same digest.
  “Didn't start the Agent” and “stayed between people” are different promises.
- **Who can act.** [Things][things] derives permitted operations from the
  object, its place, groups and roles. The store checks a write at commit.
  A link can grant access to one object. Pi records where the grant came
  from, so a used invitation can still be revoked. Expiry stops new entries.
  Removing access already given is a separate operation.

Two smaller ideas are worth keeping. On Stop, Pi returns queued human
messages to their respective senders. A colleague stopping the Agent need
not lose your draft. Between sessions, the [broker][broker] can give the
recipient of a delivered message one reply. Spending it grants no reply
back and no power to stop the other agent. Compare that with
[Banda's existing road between Tasks][talk] before adding any new right.

## A first trial for Banda

Use a test Project, two distinct Persons already allowed to work there,
a second device for one of them and a scripted Harness that records its
inputs. Give the Task a running turn. Repeat with the Agent idle.

| Action | What to check |
| --- | --- |
| Anna opens the Task twice, loses one connection, then closes the other. | Roma sees one Anna, then none. Reconnecting restores one. Presence changes no rights. |
| Anna and Roma exchange suggestions while the Agent works. | Both see the same order and authors. The Harness receives no input from the discussion, including on the next unrelated turn. |
| Roma sends their agreed sentence to the Agent. Anna adds a comment while he sends. | Both see the exact sentence and its sender. The late comment stays out. Retrying after a lost acknowledgement delivers the sentence once. |
| Anna loses access while connected and tries again from the other device. | New reads, live updates and writes stop. A fresh connection fails. After access returns, both devices still count as one Person. |

The decisive check is the Harness input. Put a distinctive phrase in the
discussion and a different one in the decision. Inspect the next turn and
the one after it for both phrases. If either Person has to guess which
text left the discussion, the trial has failed.

Keep the [engine's access decision](../architecture.md) and the existing
Thread as the starting point. The window and CLI should get the same
answer about who may act. A [side chat][side] already has a different
purpose. It lets a Person consult another Agent about the Task. Reusing it
for discussion between people would send their words to a Harness.

## What a link to one Task would have to mean

[Membership][members] and [roles][roles] belong to the machine. A link
that opens a Task for an existing member can be useful today as an address.
Giving a newcomer just that Task would require a decision about rights.
Before offering that promise, settle three questions.

1. What can Anna see of earlier turns, attached files, tool output and
   links to other Tasks? A transcript can itself contain Project data.
2. Can she comment, start a turn, stop it or answer a Question? Asking an
   Agent to run a command can reach beyond the transcript. Whose Account
   and permissions would it use?
3. Can Roma see why Anna still has access after he revokes a link? Try
   two independent grants, remove one, then the last. Check open devices,
   reconnects and queued work. Revocation cannot recall copies already read.

A new right would need an ADR and a check at the engine. The first trial
can answer the conversation question with the existing machine roles.

## Evidence and limits

On devbox with Node 26.15.1, 176 upstream tests and one local case passed
across two runs. The counts below refer to the selected [test files][tests].

| Area | Files relative to `apps/roam/`, omitting `.test.ts` | Passed |
| --- | --- | ---: |
| Invitations, roles and policy | `test/things/{invites,roles-world,policy-answers}` and `plugins/sign-in/test/invite` | 84 |
| Conversation, control, access and presence | `plugins/sessions/test/{agent-conversation,chat,session-control,session-access,presence}` | 67 |
| Messages between agents | `plugins/agent-to-agent/test/{broker,rules}` | 26 |

The extra case used the [presence fixture][presence] and in-memory Chord
links. Two people joined, one disconnected and rejoined, then lost their
role. The remaining person saw them leave. A fresh subscription was denied
until the role was restored. This exercised server logic. We did not try
two real browsers, a network outage, Radius or a live model. The Banda
trial above remains a proposal.

[roam]: https://github.com/earendil-works/pi/tree/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam
[base]: https://github.com/earendil-works/pi/blob/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam/docs/base.md
[radius]: https://github.com/earendil-works/pi/blob/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam/docs/radius-sharing.md
[chat]: https://github.com/earendil-works/pi/blob/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam/docs/sessions.md#chat-mode
[things]: https://github.com/earendil-works/pi/blob/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam/docs/things.md
[broker]: https://github.com/earendil-works/pi/blob/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam/plugins/agent-to-agent/test/broker.test.ts
[tests]: https://github.com/earendil-works/pi/blob/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam/docs/testing.md
[presence]: https://github.com/earendil-works/pi/blob/47d23946e158de9b983627774f027b2cebd39bb3/apps/roam/plugins/sessions/test/presence.test.ts
[talk]: ../adr/0166-an-agent-writes-to-any-task-of-its-person-by-one-road-on-every-machine.md
[side]: ../adr/0209-a-side-chat-knows-its-task-and-the-task-hears-none-of-it.md
[members]: ../adr/0179-a-machine-has-members-and-a-role-says-what-each-may-do.md
[roles]: ../adr/0192-a-role-has-one-name-everywhere-and-the-machine-keeps-it.md
