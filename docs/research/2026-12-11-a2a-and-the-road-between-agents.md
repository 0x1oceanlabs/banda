# A2A and the road between Agents: what fits, and what to take inside

2026-12-11. Evidence for [#2945](https://github.com/0x1oceanlabs/banda/issues/2945)
and for the slices of [ADR 0166](../adr/0166-an-agent-writes-to-any-task-of-its-person-by-one-road-on-every-machine.md)
that are not built yet. It goes on from
[the research of 2026-12-06](2026-12-06-agents-talk-to-agents.md), which
looked at how others let Agents talk. This page looks at one protocol,
A2A, against the road Banda has.

A2A was read that day from its repository's `main`: `docs/specification.md`,
`specification/a2a.proto`, `CHANGELOG.md`, `docs/whats-new-v1.md` and
`docs/topics/`. Limits: Microsoft's implementation was not confirmed on a
vendor page; no statement of Anthropic or OpenAI on A2A was found; the
1.1 items are on a branch and may change. This is no decision: an ADR is.

## 1. A2A as it is

- **Version.** 1.0.0 shipped on 2026-03-12; 1.0.1 (fixes) is the latest.
  1.1 is not released. Since August 2026 the project sits in the Agentic
  AI Foundation. The `.proto` file is the normative source.
- **Shape.** An agent is a server at a URL. A client reads its **Agent
  Card** (`/.well-known/agent-card.json`: name, skills, interfaces,
  security schemes; a signature is optional) and calls it.
- **Model.** A **context** (`contextId`) is one conversation. In it, a
  **Task** is one unit of work with a state: `SUBMITTED`, `WORKING`; the
  ends `COMPLETED`, `FAILED`, `CANCELED`, `REJECTED`; and two stops that
  wait for the caller, `INPUT_REQUIRED` and `AUTH_REQUIRED`. A Task that
  ended never starts again: what follows is a new Task of the same
  context, which names the earlier one (`referenceTaskIds`). A
  **Message** carries parts (text, bytes, a URL, data). A result is an
  **Artifact**: the spec says a Message "MUST NOT be considered a
  reliable delivery mechanism".
- **Calls.** Eleven: send a message (it waits for an end or a stop unless
  `return_immediately`), the same as a stream, get, list and cancel a
  Task, subscribe to one, four for a push address (a webhook), and the
  extended card. Three bindings: JSON-RPC, gRPC, HTTP+JSON.
- **Trust.** At the transport only: TLS and the card's scheme (API key,
  OAuth 2, OIDC, mTLS). No identity in the payload, no signed message, no
  field for "on behalf of". These are open proposals.
- **Delivery.** `messageId` is the sender's, and a server "MAY" use it to
  run a send once: nothing requires it. A receiver that is away is not
  covered. A push is tried at least once, and may come twice.
- **Who speaks it.** Google Cloud, AWS, Salesforce, SAP, ServiceNow and
  the agent frameworks. Gemini CLI is a native client. **Claude Code and
  Codex are not**: Claude Code's request was closed as not planned on
  2026-12-09. The project wraps them from outside (`a2a-serve`, a plugin
  with an `a2a` command).

## 2. The road Banda has, against it

| A2A | Banda (ADR 0166) | How they meet |
| --- | --- | --- |
| An agent at a URL, with a card of skills | A Task, by its Address; a card from `tasks`: title, Project, machine, Harness, where it stands, the Plan's line | A2A names a service. Banda names work, and its card is live |
| `contextId`, a conversation | A Task | The same thing |
| A Task, one unit of work that ends once | A turn that a `send` opened | The same thing under another name: the word "Task" is taken twice |
| `SendMessage`, which waits by default | `send`, which never waits: the reply comes back by itself | Banda has `return_immediately` and the push in one |
| A webhook the caller registers | The answer goes back by the road the ask came | Banda needs no address of the caller |
| `SUBMITTED` / `WORKING` / `COMPLETED` / `FAILED` / `CANCELED` / `REJECTED` | A turn queued / running / done / failed, interrupted / stopped; a message refused | They map one to one |
| `INPUT_REQUIRED`: the caller is asked | A Question goes to the Task's **Person**, never to the Agent that asked | No match, on purpose (ADR 0083) |
| `AUTH_REQUIRED`: the caller brings a credential | **Held**: the receiving Person says yes or no | Close in shape, other in meaning: consent is a Person's |
| `messageId`, once only if the server likes | A CommandId: once, always | Banda is stricter |
| `referenceTaskIds` | Nothing yet (#2872) | **To take** |
| An Artifact apart from Messages | The turn's last reply is the answer (#2873) | **To take** |
| `CancelTask` | An asker cannot take an ask back | **To take** |
| Parts: text, bytes, URL, data | Words only across Projects; a file by `files.bring` | Enough for now |
| `tenant` | A Project | A bridge maps it |
| A receiver away: not covered | The sender's outbox, ten minutes today; Banda Cloud's mailbox later | Banda has it |
| TLS and OAuth; the payload says no one | A peer command signed by the machine's key; the engine stamps the sender; an Agent's word is never the Person's | Banda is stricter |
| No guidance on loops or injected words | No circle along the chain; a fuse of a hundred tells; hold for a Project not trusted | Banda has it; #2947 is the hole left |
| Extensions by URI | Fields with defaults; versions by ADR 0183 | A bridge would carry Banda's own as one extension |

## 3. What this says

**A2A does not go inside.** The view of #2945 holds, for four reasons the
table shows:

1. It needs each agent to be a server others reach, with webhooks back.
   Banda's machines are peers behind one signed door, and the 2026-12-06
   research says to keep webhooks out.
2. It has no Person: no consent, no word of an Agent told from a word of
   a Person, no rule against a circle.
3. It promises less: once-only delivery is optional, and a receiver away
   gets nothing.
4. Neither Harness Banda runs speaks it. Inside, the Harness adapter is
   the bridge already, so A2A would add a layer and reach no one new.

**It fits at the border, and not first.** Claude Code, Codex and the
hosts that draw cards speak MCP. So the first door for a program outside
is `banda mcp` with a named pass (ADR 0166, decision 8) and, later, a
Banda Task shown as an MCP Task (#2958). An A2A bridge comes when a party
that speaks A2A asks, as decision 8 says. It would be a module beside the
kernel with one table: context ↔ Task, A2A Task ↔ asked turn, tenant ↔
Project, `REJECTED` ↔ refused, held ↔ `AUTH_REQUIRED` with words, a
Question ↔ `WORKING` with words (the caller is never asked what only the
Person answers).

## 4. What to take inside, with the slices that wait

A2A solved some of what the central session found missing on 2026-12-10
(#2682). Taking its shape there costs nothing now, and makes a bridge
thin later.

| From A2A | For Banda | Slice |
| --- | --- | --- |
| `referenceTaskIds`: a message names what it follows | A message between Tasks names the message it answers | #2872 |
| 1.1's `generation` on a Task, and `if_generation_match` | A count of a Task's messages, so a message says how far its writer had read: "written before your last one reached it" is two numbers compared | #2872 |
| A result is an Artifact, apart from the talk | The answer to the Agent that asked is its own thing, apart from what the Person reads; a turn cut by the Person leaves it owed | #2873 |
| `CancelTask` | An asker takes an ask back; the lead's design names it already ("the asker withdraws") | #2873 |
| A Task that ended is closed; a follow-up is a new one that names it | A reply that comes after the asking turn ended names its ask, and late replies fold into one turn | #2348 |
| The card says what an agent is for | A Task has a name and a line of what to write it about, given by its starter, and `tasks` lists the Tasks one may write to | #2875 |
| States the caller reads | The sender's card (decision 11) could also say "works" and "waits for its Person", from where the asked Task stands | new, small |

Not to take: the webhook and its config, a send that waits, the server's
own ids in place of the sender's CommandId, OAuth schemes between a
Person's own machines, and JCS for signing (two of A2A's own SDKs
disagree on its bytes, issue 2122 there: sign the bytes sent).

## 5. Open, for Roma

1. A2A stays at the border, and inside Banda takes only the shapes of
   section 4: yes?
2. Who comes first from outside? With no party named, the named pass is
   built (it serves MCP too) and the A2A bridge waits.
3. The order of the line: #2947 (the gate on an answer), then #2872 →
   #2874 → #2873 as the agents lead designed them, with section 4's
   names; then #2875 and #2876; then the named pass. Is that the order?

## Sources

- A2A: github.com/a2aproject/A2A (`docs/specification.md`,
  `specification/a2a.proto`, `CHANGELOG.md`, `docs/whats-new-v1.md`,
  `docs/topics/life-of-a-task.md`, `extensions-list.md`,
  `agent-discovery.md`, `enterprise-ready.md`, `docs/roadmap.md`);
  issues 153, 1029, 1667, 1672, 1829, 1987, 2028, 2122 there
- A2A in the Agentic AI Foundation: aaif.io/blog/a2a-joins-aaif
- Claude Code: github.com/anthropics/claude-code/issues/104852
- Gemini CLI: github.com/google-gemini/gemini-cli `docs/core/remote-agents.md`
- Wrappers: github.com/a2aproject/a2a-serve, /agent-plugins, /agentbridge
- MCP 2026-07-28: modelcontextprotocol.io/specification/2026-07-28/changelog
- AWS Bedrock AgentCore, still on 0.3's wire:
  docs.aws.amazon.com/bedrock-agentcore/latest/devguide/runtime-a2a.html
- Banda: ADR 0166, ADR 0083, ADR 0182; #2682 (comment of 2026-12-10),
  #2872 to #2876, #2947, #2348, #2958, #2961, #2968
