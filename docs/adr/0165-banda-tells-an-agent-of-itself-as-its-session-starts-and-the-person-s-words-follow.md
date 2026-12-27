---
status: accepted
date: 2026-12-06
---

# Banda tells an Agent of itself as its session starts, and the Person's words follow

_It serves [what we build](../what-we-build.md), principle 7 (Banda is an
adapter, not a Harness): Banda tells any Harness's Agent of the place it
works in, and leaves the Agent's manner to its Person; and principle 2
(text is the common language): the Person's words are text in their
settings, which an Agent changes as they do._

Roma, on 2026-12-06, after two rules for Agents (#2299, #2301) took an
afternoon to write and will take a release to reach a Task: everything
Banda tells an Agent is built into Banda, and the one text an Agent
always reads is 4,000 characters and full. They asked what a system
prompt is, and whether it is Banda's to write or the Person's. Their
answers in the chat that day are marked _decided_; the rest are our
defaults and stay Roma's to change.

## What is wrong today

- An Agent learns of Banda from `banda mcp`'s `instructions`, the brief
  (ADR 0037, decision 7). Claude Code keeps the first 4,096 characters of
  it; the brief is 3,964. Each new rule takes the place of another.
- Whether Codex reads an MCP server's `instructions` at all is not
  known: no Codex Task has been watched for it.
- The brief's rules are the skill's core again, word for word, held
  together by a test.
- Nothing tells an Agent where its Task is: a Project, No Project, a
  Copy, which machine (ADR 0156, step 1; issue #2202).
- Every word is built into the binary. A Person who wants their Agents
  to answer otherwise writes it in each Harness's own file
  (`CLAUDE.md`, `AGENTS.md`), once per account's folder: Roma has four
  accounts of Claude Code and one of Codex.
- ACP has a road Banda does not take: a client's `systemPrompt`, in
  `append` mode, on `session/new`, `load`, `resume` and `fork`. Claude
  Code's adapter and Codex's take it (`claude-agent-acp` 0.99, `codex-acp`
  2.5); `agent-client-protocol` has it behind `unstable_session_system_prompt`.

## Decisions

1. **What Banda tells an Agent is Banda's facts; how the Agent speaks is
   the Person's** (_decided_).
   - Banda's facts are what a Person could not write for it and what
     changes with Banda: its tools and when to use them, the Run on an
     `sh` block, Visuals, question cards, `later`, where the Task is.
   - The Person's are taste and manner: language, tone, "answer with
     tables", "ask before". Banda adds none of its own.
   - A rule of both kinds, as "show what has a shape" (ADR 0037, decision
     7, amended), stays in Banda's facts, short; the Person's words come
     after it and may say otherwise.

2. **Banda's facts go as the session's system prompt, appended**
   (_decided_). ADR 0156's decision 5 allowed this road; this takes it.
   - The engine passes them as ACP's `systemPrompt`, mode `append`, on
     every `session/new`, `session/load`, `session/resume` and
     `session/fork`, to a Harness whose adapter says it takes one
     (`sessionCapabilities.systemPrompt`). The Harness's own prompt stays
     whole.
   - A session takes them as it opens or resumes. One that runs keeps
     what it was given.
   - To a Harness that takes none, `banda mcp` still says the brief as
     its `instructions`. To one that takes it, `instructions` says only
     what Banda is and where its skill is, so the facts are not said
     twice. The engine tells the server which, as it starts it for the
     session.

3. **One text, made for each session.**
   - The facts are written once, in the skill's core. The brief is no
     longer a file of its own: it is the core's sections marked for it,
     still tested to fit 4,000 characters for the Harnesses that need it.
   - Each session's text ends with where it is: its Project by name, or
     No Project and that its folder is a scratch one of its own, in no
     Project (ADR 0046: Banda deletes it not); a Copy and the branch it
     was made on; the machine. ADR 0156's index of Memory goes
     here once Memory is built.

4. **The Person's words are a key of `agents.toml`** (_decided_).
   - `instructions`, a text of the Person's, any length up to 16,000
     characters, in Markdown. TOML's `"""` holds lines.
   - It goes after Banda's facts, to every Harness and every account,
     through the same road (decision 2), or after the brief where the
     road is `instructions`.
   - It is a setting as any other: `banda settings set`, the schema, the
     check, and a row in the Agents section of the settings. An Agent of
     a trusted Project changes it at its Person's word (ADR 0162), as it
     changes any key.

5. **A Project has words of its own** (_decided_).
   - A Project's `instructions`, kept with its name and pin in its
     manifest (`project.json`), and changed where those are: the
     Project's settings, and `projects.update` for an Agent of a trusted
     Project (ADR 0162).
   - They go after the Person's, to a Task of that Project and its
     Copies. A Task in No Project has none.
   - They do not replace the Project's own `CLAUDE.md` or `AGENTS.md`,
     which its Harness reads from its folder: they are for what the
     Person says of the Project without writing into its folder, as a
     Project of someone else's code.
   - _2026-12-27, Roma:_ those a Project came with, restored from a file or
     moved from a machine outside the network, are kept and shown, and its
     Agents read them only once its Person, shown them, says so: with its
     trust, or by writing them. A move inside the network brings them as
     they were.

6. **The Person sees what an Agent was given.** The Task's details
   (ADR 0163's card) name what its session started with: Banda's facts,
   the Person's words, the Project's, and whether the Harness took them
   as a system prompt or the brief. A mock comes first.
   _Amended 2026-12-16 for the new window, by Roma's choice of 2026-12-10
   (#2742, row 47): its Task details do not show this. `agents.told` still
   answers it._

## Consequences

- A rule of Banda's still reaches an Agent only with a release; the
  Person's and a Project's reach the next session that opens, with no
  release.
- The brief stops being full: Banda's facts may grow past 4,000
  characters for Harnesses that take a system prompt. They stay short on
  purpose, since every Task pays for them.
- Codex's Agents read Banda's facts for certain, where they may not have
  read the brief.
- The rule of ADR 0037 decision 7 that the brief's rules are the core's
  word for word becomes that the brief is made of the core.
- ADR 0156's decision 9, a manner as a file of Memory, has a first form
  here as a setting; Memory, when built, may take it in.
- `systemPrompt` is an unstable part of ACP. If it changes, the engine
  changes with it; the brief stays as the road that always works.

## Steps

1. **The road.** `unstable_session_system_prompt`; the engine sends the
   facts and where the Task is on every open, and `banda mcp` says the
   short `instructions` to a session that took them. Tried with a real
   Claude Code and Codex: each says, asked, what Banda told it.
2. **One text.** The brief made of the core's marked sections; the
   brief file goes.
3. **The Person's words.** `agents.toml`'s `instructions`, its schema and
   check, and the settings' row (a mock first).
4. **A Project's words.** The manifest's `instructions`, `projects.update`,
   and the Project settings' row (a mock first).
5. **What it was given**, in the Task's details (a mock first).
