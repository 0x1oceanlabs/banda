---
status: accepted
date: 2026-12-24
---

# A tool that does no harm says so

This serves [what we build](../what-we-build.md), principle 2 (text is the
common language). It changes
[ADR 0173](0173-banda-mcp-is-the-methods-table-s-third-face-and-lists-an-agent-s-hot-verbs.md),
decision 2, which gave the methods table no word for a hint. Roma answered
a Question on 2026-12-24:

> **Сказать Codex, что `ask` и `plan` безвредны, чтобы он их не
> блокировал?** (Tell Codex that `ask` and `plan` are harmless, so that it
> does not block them?)
>
> Offered: «Пометить ask и plan», «Только пояснить в описании», «Оставить
> как есть» (mark both; only explain it in the description; leave it).
>
> Answered: **«Пометить ask и plan»**. The price was named there: Codex
> checks no more what an Agent writes in a Question and in a Plan.

## Context

A real Codex, in one Task of six, had its own reviewer refuse `ask` twice:
"This sends internal policy drafts and business metrics to the unverified
Banda destination" ([#5410](https://github.com/0x1oceanlabs/banda/issues/5410)).
The Agent asked in its reply's text instead, so the Person got no Question.

Codex sends a tool's call to approval by the tool's hints. Of one that says
nothing it assumes, as MCP does, that it may destroy and that it reaches
the open world. Banda said nothing of any tool that acts.

## Decision

1. **A line of `methods!` may say `harmless`, after its `tool`.** It is a
   claim of a tool that acts: it destroys nothing that was kept, and it
   reaches no one outside Banda. `banda mcp` lists it with
   `destructiveHint: false` and `openWorldHint: false`. As before, a hint is
   what a client may plan by and never a right.
2. **`ask` and `plan` say it, and no other tool.** Both only show the
   Person something in Banda. A Question's page loads nothing from the web,
   in the window and in a tab. A new Plan takes the place of the one
   before, which stays in the Project's log. Both are read where the
   Person's Tasks are: on their machines, and by their Arc's Agent.
3. **A test holds the list.** A tool joins it with its claim checked, as a
   Harness's reviewer then judges its calls no more.

These do not say it: `show_visual`, whose page loads web addresses; `tell`
and `send`, which reach other Agents; `draft_issue`, which may end in
public.

Banda writes nothing of this into the Person's Codex configuration, which
is theirs: whoever wants each call asked sets it there.
