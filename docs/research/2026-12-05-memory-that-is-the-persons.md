# Memory that is the Person's: how Agents remember today, and what of it can be carried

Evidence for a memory in Banda that the Person owns: kept in files,
read by any Agent on any Harness, taken out whole and tied to no vendor.
It looks at what the Harnesses and the assistants keep today, where they
keep it, how it reaches the model, and above all what a Person can read,
take out and bring in.

- **Date:** 2026-12-05.
- **Sources:** this machine (Roma's Mac: Claude Code 2.1.332, Codex CLI
  0.172.0, Banda Dev), read for structure and counts only, never for
  what the memories say; the docs of Claude Code, Claude's apps and API,
  ChatGPT, Codex, Cursor, Windsurf, GitHub Copilot, Gemini CLI,
  opencode, Amp, goose, Cline, Roo Code, Zed, T3 Code, Herdr, Conductor,
  ACP, Letta, Mem0, Zep/Graphiti, LangGraph, LlamaIndex, Cognee, Basic
  Memory, the MCP memory server, the Data Transfer Initiative; papers
  and write-ups named in each part. URLs are at the end.
- **Limits:** research, not a decision. Tags: [here] seen on this
  machine, [docs] official docs, [src] read in source, [issue]
  forum/blog/press, [inf] inferred. The web pages were read on
  2026-12-05 by four Agents through a fetch that summarises, so a quoted
  phrase should be checked on its page before it is quoted again.
  "Unverified" marks what no primary source confirmed that day. Nothing
  was built or run: no memory was moved between two Harnesses to see
  what an Agent makes of it.

## 1. What Banda has today

- An Agent is the AI at work in one Task, with no name or settings of
  its own (ADR 0006, decision 4).
- A Task's history is Banda's, in the Project's log, and goes with the
  Task to another account or Harness (ADR 0078).
- Banda keeps no memory for an Agent and says nothing of one. What an
  Agent is told as a Task starts is `platform/skill/BRIEF.md`, 741
  words, compiled into the binary (`platform/skill/src/lib.rs`), the
  same for every Task. It does not say whether the Task is in a Project
  or in No Project.
- A Task in No Project is in a Project of its own under
  `~/Banda/scratch/<date>-<id8>/` (ADR 0046), a folder that is no git
  repository.
- A Task may work in a Copy, for a git repository a worktree in
  `~/Banda/copies/` (ADR 0145).
- No ADR and no earlier research is about an Agent's memory. The word
  appears for RAM, and once for ChatGPT's Projects
  (`2026-11-08-chatgpt-space.md`).

## 2. What this machine shows

Counts and file layouts only. [here]

**Claude Code** keeps memory by working folder,
`~/.claude/projects/<key>/memory/`.

- 80 keys are known. 20 hold memory: 123 files, each a markdown file
  with frontmatter, beside a `MEMORY.md` index.
- 3 keys are Banda's scratch folders. None holds a memory. The Agent of
  the Task this was written in was given such a folder: whatever it
  saved there, no later Task would read.
- 31 keys are worktrees. None holds a memory, and that is no loss: the
  key comes from the git repository, so worktrees share the
  repository's memory (part 3). A Copy (ADR 0145) therefore keeps its
  Project's memory with no work of Banda's.
- One repository was moved to a new path. Its 4 memory files stayed
  under the old path's key, and the new path began again with others.
- The frontmatter is not one shape. Of 103 files, 82 carry `type` under
  `metadata` and 21 at the top; 31 carry `modified`. The types are
  `project` (59), `feedback` (26), `reference` (12) and `user` (6).
- **A Task moved between Projects keeps its talk and not its memory.**
  The Task was moved from No Project into the `banda` Project while
  this was written. The folder changed, `AGENTS.md` arrived, the whole
  conversation stayed. The Project's three memories did not reach the
  Agent, whose instructions still named the scratch folder's empty one.

**Codex** keeps one memory for the whole machine, `~/.codex/memories/`.

- `memory_summary.md` (11 KB): a profile of the Person, their
  preferences, general tips, and "What's in Memory" under a heading per
  working folder.
- `MEMORY.md` (67 KB): task groups, each with the summaries it came
  from, keywords, "Reusable knowledge" and "Failures and how to do
  differently".
- `raw_memories.md` (115 KB) and `rollout_summaries/` (32 files, one per
  session).
- It is written by Codex in the background, from the sessions: two
  SQLite files beside it hold `jobs`, `stage1_outputs` and
  `consolidation_progress`. The folder is a git repository with one
  commit, "Initialize Codex git baseline".
- `config.toml` has `[memories]` with `generate_memories` and
  `use_memories`.
- The newest file is of 2026-11-14, and so is the newest session in
  `~/.codex/sessions/`: it learns only from sessions of its own, and
  there were none since. A second folder, `memories_v2/`, holds a
  smaller memory last written on 2026-11-10; the docs call it the
  default for a new installation.

So the two Harnesses on one machine disagree on every point that
matters to a Person who uses both: where the memory is, what it is
keyed to, who writes it and when.

| | Claude Code | Codex |
| --- | --- | --- |
| Keyed to | the git repository, or the folder | the machine (`CODEX_HOME`) |
| Written | by the Agent, in the Task, as it sees fit | by a background job, from the sessions |
| Shape | an index and a file per memory | a summary, a long file, raw notes |
| A second account | [inf] its own configuration folder, so its own memory (ADR 0078) | the same |

## 3. Claude Code, and Claude's apps and API

**Claude Code.** [docs]

- `CLAUDE.md` is the Person's: managed, user (`~/.claude/CLAUDE.md`),
  project and local. Files from the working folder upward are loaded
  whole at the start. `@path` imports, four hops deep. `AGENTS.md` is
  read when no `CLAUDE.md` is there.
- Auto memory is the Agent's: `~/.claude/projects/<project>/memory/`,
  where `<project>` comes from the git repository, "so all worktrees
  and subdirectories within the same repo share one auto memory
  directory"; outside git it is the folder. The first 200 lines or 25
  KB of `MEMORY.md` are loaded at the start, and the rest is read with
  the file tools when wanted.
- It is "plain markdown you can edit or delete at any time", and it is
  "machine-local… not shared across machines or cloud environments".
- A sub-agent may have a memory of its own
  (`~/.claude/agent-memory/<name>/`), under the same index rule.
- `autoMemoryDirectory` moves the folder. [inf] It is the one switch
  with which Banda could point Claude Code's own memory at a folder of
  Banda's, at the cost of setting a Harness's configuration.

**Claude's apps.** [docs]

- Memory is on Anthropic's servers, as topics the Person reads, edits
  and deletes in the settings. There is the account's and one per
  project; a project uses its own and the account's, never another's.
- Taking it out: copy from the settings, or ask Claude to write it out.
  It is text with no format. The account's data export is said to hold
  the memory entries.
- Bringing it in: paste. Anthropic supplies a prompt to run in the
  other assistant; the answer is pasted into "Start import". It is
  called experimental.
- How it reaches the model, and its limits: unverified.

**The API.** [docs]

- The memory tool (`memory_20250818`) is the plainest contract found:
  six commands on files under `/memories` (`view`, `create`,
  `str_replace`, `insert`, `delete`, `rename`), and "your application
  runs each request against storage you control". Nothing is loaded
  before; the model is told to look in the folder first. The docs ask
  for a check of paths, a cap on sizes and an expiry.
- Managed Agents have memory stores on Anthropic's servers: text
  documents by path, mounted as files, 100 kB a memory, each change a
  version kept 30 days, read and written through the API.

## 4. Codex and ChatGPT

**Codex.** [docs] and [src] (`openai/codex` at `86b516bd`).

- `AGENTS.md` is the Person's: `~/.codex/AGENTS.md`, then one file a
  folder from the git root down to the working folder, joined whole,
  up to 32 KiB (`project_doc_max_bytes`).
- Memories are Codex's own, and off unless switched on
  (`[features] memories = true`). They are files, as part 2 found
  them, and they are built in two phases. First a model reads each
  idle session (idle for 6 hours or more, no older than 30 days, 16 a
  start) and writes a raw memory and a summary into the SQLite state,
  with secrets taken out. Then a sub-agent rewrites the files from
  them.
- What reaches the model at the start is `memory_summary.md`, cut to
  2,500 tokens. The Agent then searches `MEMORY.md` and opens a
  session's summary when it wants one. It is the same index-then-read
  shape as Claude Code's, reached from the other side.
- The docs call the files "generated state" and advise against editing
  them by hand as the way to steer them. They can be reset. There is
  no command to take them out or bring them in; they are files and
  copy as files.
- A session is `~/.codex/sessions/YYYY/MM/DD/rollout-….jsonl`.

**ChatGPT.** [docs]

- Memory is on OpenAI's servers, in two layers. Saved memories are
  what the Person asked it to remember or it chose to; the Person
  reads, edits and deletes them in the settings. "Reference chat
  history" is drawn from past chats, changes as ChatGPT sees fit, and
  cannot be read in full: its summary "may not include every detail or
  source".
- A project has either the account's memory or a memory of its own
  that sees only that project's chats. A shared project always has its
  own.
- How either reaches the model is not documented.
- Taking it out: the data export is a ZIP with `conversations.json`,
  the files used in chats, and the custom instructions. Whether the
  saved memories or the summary are in it is unverified: no official
  page lists them.
- Bringing it in: none. "ChatGPT does not support fully merging
  accounts or moving conversations." The official way is to upload
  `conversations.json` into one new chat as a file to refer to.

**A manner is not a thing a Person holds.** [docs], [issue]

- Voice runs on a model of its own (GPT-Live-1.1 at the time of
  reading), apart from the text models. A voice chat leaves a
  transcript that is "not verbatim"; the audio is kept 30 days.
- The manner has changed under its users five times in the record:
  the Sky voice paused (2024-05-19); GPT-4o taken out of the picker at
  GPT-5's launch and returned within days after an outcry (2025-08);
  Standard Voice's retirement planned and reversed (2025-09); GPT-4o
  retired from ChatGPT on 2026-02-13, OpenAI saying that some
  "preferred GPT-4o's conversational style and warmth" and pointing
  to new style and tone controls; and Advanced and Standard voice
  both retiring on 2026-12-11, six days after this was written.
- Each time, what a Person kept was the transcripts and their own
  instructions. Nothing else of the manner is theirs to keep.

**The API.** [docs] The Agents SDK's sandbox memory is the Codex
scheme given to developers: `memory_summary.md`, `MEMORY.md` and
session summaries in a folder the developer owns.

## 5. Other Harnesses, and the workspaces over them

[docs] unless tagged.

- **`AGENTS.md`** standardises a file name and a place for plain
  markdown, and nothing in it. It is kept by the Agentic AI Foundation
  under the Linux Foundation. About twenty tools read it. They do not
  agree on nesting: nearest wins (the convention), all joined
  (opencode), first match only (Zed).
- **Cursor** took its Memories out in version 2.1.17, with a command to
  write them into a rules file once. [issue] Its docs now redirect to
  another product's name; that was not followed up.
- **Windsurf** makes memories by itself, for one workspace only, and
  brings them back "when it believes that they are relevant". Where
  they are kept and how to take them out: unverified.
- **GitHub Copilot** keeps memory on GitHub's servers: facts about a
  repository, shared with its collaborators and each with citations
  checked against the branch before use, and a user's preferences.
  Repository facts expire, in 90 days by default. No files, and no
  export of a repository's facts was found.
- **Gemini CLI** had a `save_memory` tool and removed it: the Agent now
  edits markdown. Team facts go to the repository's `GEMINI.md`, the
  Person's preferences to `~/.gemini/GEMINI.md`, private notes to
  `~/.gemini/tmp/<project-hash>/memory/MEMORY.md`, an index over files
  beside it. [src] An experimental Auto Memory mines past sessions into
  drafts the Person accepts in an inbox.
- **goose** keeps files in `.goose/memory/` and
  `~/.config/goose/memory/`, all "included in every prompt".
- **Cline's Memory Bank** is a habit, not a feature: instructions tell
  the Agent to read and update six markdown files in the repository.
- **opencode, Amp, Roo Code and Zed** have instructions and no memory.
  Amp's Agents read old threads instead, kept on Amp's servers.
- **T3 Code, Herdr and Conductor**, the workspaces over other Agents,
  add no memory of their own. They leave it to the Harness.

Two things repeat. The tools that began with a memory tool or a store
of their own went to files (Cursor, Gemini CLI). And the shape that
three of them reached apart is the same: **a short index that is always
loaded, over files that are read when wanted** (Claude Code, Gemini
CLI, Letta's MemFS in part 7).

## 6. ACP: the roads by which Banda could give an Agent an index

[docs]; roads 2 to 4 are inferred from the protocol's shape.

ACP has no word for memory. What it has at a session's start:

1. `systemPrompt` on `session/new`, stable since 2026-11-06. With
   `mode: "append"` it adds text to the Agent's own instructions, where
   the Agent says it can (`sessionCapabilities.systemPrompt`). It is
   taken again on `session/load` and `session/resume`.
2. A block of text at the head of the first `session/prompt`.
3. An MCP server the client names in `mcpServers`, whose instructions
   and tools the Agent gets. This is how `BRIEF.md` arrives today.
4. A file the Harness reads by itself, as `AGENTS.md`, reached through
   `additionalDirectories` where needed.

Whether Banda's adapters for Claude Code and Codex pass `systemPrompt`
through was not checked.

## 7. Memory layers, and memory in files

**Layers with a store of their own.** [docs]

| | Kept in | As | Can a Person read it raw | Taken out |
| --- | --- | --- | --- | --- |
| Letta, blocks and archival | a database and a vector store | strings; passages | no | `.af`, see below |
| Letta MemFS | a git repository | markdown with frontmatter | yes | the repository |
| Mem0 | Qdrant and SQLite | extracted facts | no | unverified |
| OpenMemory | Docker and a vector store | memories | a dashboard | none described |
| Zep / Graphiti | a graph database | facts with the time they held | no | unverified |
| LangGraph Store | memory or a database | JSON under a namespace | no | through its API |
| LlamaIndex | SQLite and a vector store | a queue and blocks | no | none described |
| Cognee | SQLite, LanceDB, a graph file | a graph and chunks | no | none described |

**Memory in files.** [docs]

| | Kept in | As | Index |
| --- | --- | --- | --- |
| Claude Code auto memory | a folder per repository | markdown, frontmatter `type`, `modified` | `MEMORY.md`, 200 lines or 25 KB |
| Letta MemFS | a git repository | markdown, frontmatter `name`, `description` | `MEMORY.md`; root files load every turn |
| Gemini CLI | a folder per project hash | markdown | `MEMORY.md` |
| Basic Memory | a folder, and a SQLite index beside it | markdown; `- [category] text #tag`; `- relation [[Target]]` | none; opens in Obsidian |
| MCP memory server | one `memory.jsonl` | entities, relations, observations | none |
| Claude memory tool | the application's | any text | the folder's listing |

**What `.af` teaches.** Letta's Agent File was the one format made to
carry a whole agent: its prompt, memory blocks, messages and tools. No
other framework reads it; converters stayed an unticked line of its
roadmap; and Letta's own docs now say its newer products "no longer
support .af import or export". The archival memory was never in it. A
vendor's format for carrying an agent did not outlive two years. Letta
went to a git repository of markdown instead.

**Measured.** [issue] Letta reports an agent with only a file search
and `grep` over the history at 74.0% on LoCoMo, against 68.5% that Mem0
reports for its graph. It is a vendor's own number, and its authors
conclude that "current memory benchmarks may not be very meaningful".
Others dispute each other's numbers on the same test. What it supports
is small and enough: files with a search are not known to be worse.

## 8. Tending the memory, and what goes wrong

**Tending.** A memory that only grows fills with things that were true.

- Generative Agents (2023) wrote reflections over the raw record.
  Sleep-time compute (2025) thinks over the context while nothing is
  asked. A-MEM (2025) links notes and lets a new one change old ones.
- Letta's "dreaming" runs sub-agents after some steps and commits to
  the memory's git repository, in a worktree, with a review if wanted.
- Claude's apps merge duplicates and move outdated lines under a
  History heading, in the background. [docs]
- Zep does not delete a fact that stopped being true: it marks when it
  held. Copilot checks a fact's citations against the code before
  using it.
- OceanDB's Dreamer, Roma's own, is of this family: a nightly pass that
  acts on what can be undone and turns the rest into proposals for the
  Person. [here] (read from its skill's description only)

**What goes wrong.**

- **Memory is a door that stays open.** A page an Agent read planted
  instructions in ChatGPT's memory that sent later chats out (Rehberger,
  2024-09-20). A document did the like to Gemini (2025-02-10). MINJA
  poisons an agent's memory through ordinary questions alone. [issue]
  Whatever an Agent writes into memory after reading the web is read
  again by every later Agent as the Person's own.
- **What was said in one place comes out in another.** CIMemories
  (2026) reports that such leaks grow as memory grows, and that telling
  the model to be careful does not stop them. ChatGPT's own help warns
  that memory can reach a shared page (`2026-11-08-chatgpt-space.md`).
- **Stale and wrong.** One of the three memories of the `banda` Project
  on this machine names two worktrees where there are now more than
  ten. [here]

## 9. Carrying it: the standards and the law

- **No standard carries memory.** The Data Transfer Initiative has
  principles (2025-08) and a JSON schema for an AI conversation's
  history, with one company implementing it; the schema has messages
  and no memories. Its post of 2026-09 calls the progress "inconsistent
  and very incomplete". Stanford's Human Context Protocol has no
  published specification. Nothing was found at the W3C or in MCP.
- **What exists is copy and paste.** Claude takes in what another
  assistant was asked to write out about the Person. It is a prompt and
  a text box.
- **The law covers what was given, not what was concluded.** GDPR
  Article 20 gives a Person the data they "provided", in a "structured,
  commonly used and machine-readable format". A chat's history is that.
  Whether a memory the assistant concluded is, is disputed
  (unverified). The DMA's portability binds only gatekeepers, and no AI
  assistant was found named one.

## 10. What a Person can carry, in one table

"Yes" for taking out means whole and in a form another tool can read.

| | Where it is | Read it | Take it out | Bring it in | Follows a moved folder | Other Harness reads it |
| --- | --- | --- | --- | --- | --- | --- |
| `AGENTS.md` | the repository | yes | yes | yes | yes | yes |
| Claude Code auto memory | this machine, by repository | yes | copy the folder | copy the folder | no | no |
| Codex memories | this machine | yes | copy the folder | copy the folder, unsupported | n/a | no |
| ChatGPT saved memories | OpenAI | in settings | by hand; in the export, unverified | no | n/a | no |
| ChatGPT chat-history memory | OpenAI | not in full | no | no | n/a | no |
| ChatGPT chats | OpenAI | yes | yes, a ZIP | no | n/a | as a file to read |
| A model's or a voice's manner | the vendor's model | | no | no | | no |
| Gemini CLI private notes | this machine, by hash | yes | copy the folder | copy the folder | no | no |
| Claude's apps | Anthropic | in settings | as loose text | by paste | n/a | no |
| Copilot Memory | GitHub | in settings | no | no | n/a | no |
| Windsurf memories | this machine | in a panel | unverified | no | no | no |
| Letta | its database | through its API | `.af`, withdrawn | `.af`, withdrawn | n/a | no |
| Banda today | nowhere | | | | | |

No row has "yes" throughout but `AGENTS.md`, which the Person writes by
hand and which holds instructions, not what was learned.

## 11. What it means for Banda

Findings, not decisions.

1. **The place is free.** No workspace over other Agents keeps a
   memory, and no Harness's memory is read by another. A memory that
   outlives the Harness can only be kept above the Harness, which is
   where Banda is.
2. **The shape is settled by others' experience:** markdown files with
   a little frontmatter, a short index that is loaded, and the rest
   read when wanted. Three tools reached it apart, and two that began
   elsewhere came to it.
3. **A format made for carrying is the wrong bet.** `.af` was
   withdrawn by its maker, and the one schema with a standards body
   behind it leaves memory out. What survived everywhere is a folder a
   Person can open.
4. **The key must not be a path.** Every memory keyed to a folder here
   was lost or split by a move: a repository renamed, a Task in a
   dated scratch folder, a Task moved between Projects. A Project's id
   and the Person are steadier keys than where a folder stands.
5. **There are two roads to the Agent, and one of them is new.** The
   MCP server's instructions, as today, or ACP's `systemPrompt` in
   append mode. Either can carry an index of a few lines.
6. **Two memories will stand side by side.** The Harness's own goes on
   by itself. Banda can leave it, point it at a folder of Banda's
   (`autoMemoryDirectory` for Claude Code; no such switch was found
   for Codex), or read it in. Each Harness's is a different shape, so
   reading them in is a converter per Harness. Codex's is written to
   be regenerated, not edited, so it can be read from and not written
   to.
7. **Who wrote a memory, and from what, has to be in it.** The
   poisonings all worked because what an Agent wrote down after
   reading a page looked the same as what the Person had said. Banda
   already names the author of every record (principle 1); a memory
   needs its source too.
8. **A wall between memories is a requirement, not a nicety.** Leaks
   across contexts grow with the memory and are not stopped by asking
   the model. A Project's memory and the Person's must be apart in the
   store, with the Person's switch between them.
9. **Tending comes later and has a known safe shape:** a pass in a
   copy, a diff the Person can read, facts marked as no longer true
   rather than deleted. OceanDB's Dreamer is Roma's own work of this
   kind.
10. **A voice and a manner are not in any of this.** What a Person
    grows fond of in an assistant is in the vendor's model and voice
    as much as in the text. A memory in files carries what the
    assistant knew and how it was told to speak. It does not carry how
    it sounded.

## Not looked into

- Whether an Agent on one Harness makes good use of memory written by
  an Agent on another: it needs a trial, not reading.
- Banda's adapters and ACP's `systemPrompt`.
- How a Person's memory reaches their other machines (principles 5 and
  9); no tool looked at here does it without its vendor's servers.
- Whether ChatGPT's export holds the saved memories: it needs one
  export opened.
- Voice.

## Sources

Read on 2026-12-05.

**Claude:**
<https://code.claude.com/docs/en/memory>,
<https://code.claude.com/docs/en/sub-agents>,
<https://code.claude.com/docs/en/skills>,
<https://support.claude.com/en/articles/11817273-using-claude-s-chat-search-and-memory-to-build-on-previous-context>,
<https://support.claude.com/en/articles/12123587-importing-and-exporting-your-memory-from-chatgpt-and-other-ai-providers>,
<https://support.claude.com/en/articles/9450526-how-can-i-export-my-claude-data>,
<https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool>,
<https://platform.claude.com/docs/en/managed-agents/memory>.

**Codex and ChatGPT:**
<https://github.com/openai/codex/blob/main/codex-rs/memories/README.md>,
<https://learn.chatgpt.com/docs/customization/memories?surface=app>,
<https://learn.chatgpt.com/docs/agent-configuration/agents-md>,
<https://learn.chatgpt.com/docs/config-file/config-reference>,
<https://help.openai.com/en/articles/8590148-memory-faq>,
<https://help.openai.com/en/articles/10169521-projects-in-chatgpt>,
<https://help.openai.com/en/articles/7260999-how-do-i-export-my-chatgpt-history-and-data>,
<https://help.openai.com/en/articles/9106926>,
<https://help.openai.com/en/articles/8096356-custom-instructions-for-chatgpt>,
<https://help.openai.com/en/articles/8400625-voice-chat-faq>,
<https://help.openai.com/en/articles/20001638>,
<https://openai.com/index/retiring-gpt-4o-and-older-models/>,
<https://openai.com/index/how-the-voices-for-chatgpt-were-chosen/>,
<https://openai.github.io/openai-agents-python/sandbox/memory/>.

**Other Harnesses and workspaces:**
<https://agents.md/>,
<https://forum.cursor.com/t/memories-not-showing/143820>,
<https://docs.devin.ai/windsurf/plugins/cascade/memories.md>,
<https://docs.github.com/en/copilot/concepts/agents/copilot-memory>,
<https://raw.githubusercontent.com/google-gemini/gemini-cli/main/docs/cli/gemini-md.md>,
<https://raw.githubusercontent.com/google-gemini/gemini-cli/main/docs/tools/memory.md>,
<https://raw.githubusercontent.com/google-gemini/gemini-cli/main/docs/cli/auto-memory.md>,
<https://opencode.ai/docs/rules/>,
<https://ampcode.com/docs/markdown/threads>,
<https://goose-docs.ai/docs/mcp/memory-mcp>,
<https://docs.cline.bot/prompting/cline-memory-bank>,
<https://zed.dev/docs/ai/instructions.md>,
<https://github.com/pingdotgg/t3code>,
<https://github.com/ogulcancelik/herdr>,
<https://www.conductor.build/docs/>.

**ACP:**
<https://agentclientprotocol.com/protocol/v1/session-setup.md>,
<https://agentclientprotocol.com/announcements/client-system-prompt-stabilized.md>.

**Layers and files:**
<https://docs.letta.com/guides/agents/memory>,
<https://docs.letta.com/letta-code/memfs>,
<https://www.letta.com/blog/context-repositories>,
<https://github.com/letta-ai/agent-file>,
<https://docs.letta.com/guides/agents/agent-file>,
<https://docs.mem0.ai/open-source/overview>,
<https://mem0.ai/blog/introducing-openmemory-mcp>,
<https://github.com/getzep/graphiti>,
<https://docs.langchain.com/oss/python/langgraph/memory>,
<https://developers.llamaindex.ai/python/framework/module_guides/deploying/agents/memory/>,
<https://github.com/topoteretes/cognee>,
<https://github.com/modelcontextprotocol/servers/tree/main/src/memory>,
<https://github.com/basicmachines-co/basic-memory>,
<https://www.letta.com/blog/benchmarking-ai-agent-memory>.

**Tending and what goes wrong:**
<https://arxiv.org/abs/2304.03442>,
<https://arxiv.org/abs/2504.13171>,
<https://arxiv.org/abs/2502.12110>,
<https://docs.letta.com/guides/agents/architectures/sleeptime>,
<https://embracethered.com/blog/posts/2024/chatgpt-macos-app-persistent-data-exfiltration/>,
<https://embracethered.com/blog/posts/2025/gemini-memory-persistence-prompt-injection/>,
<https://arxiv.org/abs/2503.03704>,
<https://arxiv.org/abs/2511.14937>,
<https://arxiv.org/abs/2402.17753>,
<https://arxiv.org/abs/2410.10813>.

**Carrying:**
<https://dtinit.org/blog/2025/08/26/path-forward-AI-portability>,
<https://schemas.pub/schemas/24>,
<https://dtinit.org/blog/2026/09/01/shifting-locus-AI-portability>,
<https://digitaleconomy.stanford.edu/project/portable-memory/>,
<https://gdpr-info.eu/art-20-gdpr/>,
<https://digital-markets-act.ec.europa.eu/businesses-portal/end-user-data-portability_en>.
