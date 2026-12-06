# Agents talk to Agents: how others do it

2026-12-06. Evidence for [ADR 0166](../adr/0166-an-agent-writes-to-any-task-of-its-person-by-one-road-on-every-machine.md).
Vendor docs read that day; claims from secondary sources are marked so in
the sources. Limits: Factory and Amp not covered; the Cursor rebrand and
Pulse retirement not confirmed on vendor pages.

## 1. What Banda has today

| Capability | Where | Limit |
| --- | --- | --- |
| `tasks`, `read` | `apps/agents/engine/src/lib.rs` | own Project only |
| `send` (ADR 0019) | `lib.rs`, `rules/to_thread.rs` | queues an `Asked` turn in another Task of the same Project, or starts a child Task; last reply comes back by itself (`Answered`). Rules: no circle, not over a Question, own Project |
| Sender stamped by the engine | pass → `Participant::Agent` | the model never says who it is; the Harness reads "another Agent writes, not your Person's word" |
| Told turns (ADR 0159) | `notices.rs` | only `pulls` tells; 10 turns in a row without the Person |
| `later` / `wake` | `laters.rs` | own Task only; `later(on:)` on a branch |
| CLI `banda call` | `engine/src/main.rs` | under a pass = the pass's Project; **without a pass = the owner**, so an outside program's message is recorded as the Person's |
| `banda --host` | `engine/src/there.rs` | refused under an Agent's pass |
| Between machines | ADR 0125, 0164 | only moves and the network's log; ADR 0082 d15 puts Agent work across hosts off until "store-and-forward peer commands with a receiver-side grant" |
| Across Projects | ADR 0162 d2 | decided, not built: the wall still holds |

Gaps: no discovery beyond one Project, nothing across machines, no "wake me
when Task B ends", no tell-without-reply, no identity for an outside agent,
no `agents.*` facts published.

## 2. What others do (late 2026)

| System | Find | Address | Wakes receiver | Across machines | Trust |
| --- | --- | --- | --- | --- | --- |
| Claude Code cross-session (`ListAgents`, `SendMessage`) | list of local, cloud, Remote Control sessions | session name (+ short id) | yes: between tool calls, or a new turn if idle; `notify_when_idle` | via Anthropic's servers, queued while offline | never the Person's consent; receiver accept / hold / refuse; rate limits, dedup, 50 queued |
| Claude Code agent teams | team config `members` | teammate name | yes | no | file mailbox, shared task list with locks |
| Claude Projects | coordinator starts threads | thread | coordinator told on finish | cloud + Remote Control | "sees what threads report, not every step" |
| Claude Duet | — (one personal agent) | one main thread | polls apps on a schedule | own cloud computer | asks before send / pay / sign / delete |
| Codex / Responses multi-agent | `list_agents` (tree) | name | `send_message` does not, `followup_task` does; `wait_agent` | Agents API in the cloud | parent's sandbox |
| A2A 1.0 (LF / AAIF) | Agent Card at `/.well-known/agent-card.json`, signed (JWS) | URL | task states submitted → working → input-required → completed / failed | HTTPS, SSE, webhooks | TLS + auth per request; no loop or on-behalf-of guidance |
| MCP 2026-07-28 | `server/discover` | tool | Tasks extension: handle, ttl, `input_required` | stateless HTTP | the Harness's door to tools, not agent-to-agent |
| MCP Agent Mail | register in a project | adjective+noun name | no, agents poll | no | contact must be approved first; file leases with TTL |
| Gemini CLI | `/agents` | A2A card URL | remote subagent | yes, through A2A | — |
| Microsoft red team (2026-04) | — | — | — | — | a worm reached 6/6 agents and looped 12 min; advice: untrusted input, hop and rate limits, provenance, a human at every layer |

What recurs: address by name through a registry; a mailbox per agent; two
verbs, "tell" and "make it work"; the finished worker tells its parent so
nobody polls; a peer's message is never consent; one inbox for the human
sorted by "needs you"; a proactive agent is a coordinator with a schedule
and events that asks before acting.

What to avoid: a second identity root (web domains, DIDs) for one Person's
machines; webhooks between peers; polling; a chat model inside the kernel.

## Sources
- Claude Code: code.claude.com/docs/en/cross-session-messaging.md, agent-teams.md, agent-view.md, channels.md, claude-projects.md
- Claude Duet: support.claude.com/en/articles/17631495-get-started-with-claude-duet
- A2A 1.0: a2a-protocol.org/latest/specification/ ; a2a-protocol.org/latest/topics/a2a-and-mcp/
- MCP 2026-07-28: modelcontextprotocol.io/specification/2026-07-28/changelog ; seps/2663-tasks-extension
- OpenAI multi-agent: developers.openai.com/api/docs/guides/responses-multi-agent.md
- MCP Agent Mail: github.com/Dicklesworthstone/mcp_agent_mail
- Microsoft Research, red-teaming a network of agents (2026-04-30)
- Gemini CLI remote agents: geminicli.com/docs/core/remote-agents/
