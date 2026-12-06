---
status: accepted
date: 2026-12-04
---

# Settings show what a Person changes, and the files keep the rest

_It changes ADR 0016 (decision 3: a section names its file; decision 4: a
new key shows in the Pane; decision 8: the sections) and ADR 0100
(decision 6: the look's other keys as rows). Code is cited from main at
`fd26ef9b`._

ADR 0016 made every key of a settings file a row: "a new key shows in
the Pane, its search and the skill with no list kept by hand". By
2026-12-04 that is some 200 controls in 16 sections. Appearance alone
has about 94 rows, 44 of them the springs and easings of `motion.*`.
Each section's name stands beside its file's.

Roma, 2026-12-04: the settings look "made for machines". What is not
the main thing leaves the window and stays in the config files for the
Agents; the window is simple and clear, and the depth is the Agents'.
Roma chose the mock of that day (`settings-simple`): Appearance with a
theme, the mode, the accent, the corners, the glass and the text size,
eleven sections in three groups, and one card at a section's foot that
says what else its file holds.

ADR 0100 (decision 6) had the same thought for the look alone: "The
rest is in files; while Settings draws look.toml's other keys from its
schema, they stay as rows under these." This ADR ends that "while", for
every file.

**Decision.**

1. **A key is a row only when its struct says it is a Person's.**
   - The mark is written once, in Rust, beside the key's doc comment,
     and goes into the key's schema as `x-person`, as a file's class
     goes as `x-class` (`platform/look/engine/src/file.rs:186`).
   - A section draws the marked keys of its files, and the rows it
     draws itself, as before. A key with no mark has no row.
   - A key is marked when a Person changes it more than once and can
     tell what it does from its row alone. In doubt it is not marked:
     a mark is easier added than taken back.
   - This changes ADR 0016, decision 4: a new key shows in the search
     and the skill by itself, and in the Pane once it is marked.

2. **Every key stays in reach.**
   - The search finds every key, marked or not, and draws the row it
     finds as any row, with its ↶ and its layer. So the Banda menu's
     `settings.<section>.<row>` opens any key still.
   - The file holds every key with its comment, and its schema
     completes it in an editor (ADR 0016, decision 4).
   - The skill shows every key to an Agent (ADR 0012).

3. **A section's foot says what else there is.**
   - Where a section's files hold keys it does not draw, one card
     stands at its foot: how many, of what kind in a few words, and
     two buttons.
   - "Open the file" opens it, as the section's file name did.
   - "Ask an Agent" opens a New Task that asks its Agent to change that
     file: the Agent asks the Person what, and sets it. It starts as
     Problems' "Look into" does, at the click.
   - The list of sections names no file. This changes ADR 0016,
     decision 3, in its last sentence.

4. **Eleven sections in three groups.** This replaces the list ADR 0016
   (decision 8) grew into.
   - Appearance, Layout (Tiling and Sidebar), Notifications (Sounds &
     calls), Keys.
   - Work: Agents, Projects, Machines (with Devices).
   - Apps: a section an App declares (`Module.settings`), as today:
     Terminal, Browser, Files.
   - At the foot: About & privacy (General, Sharing, Problems, and the
     settings files' list).
   - A line that holds more than one section shows them as tabs over
     its page: Layout has Tiling and Sidebar. A section keeps its id,
     so a link to it opens its line at its tab.

5. **An Agent reads a setting as it writes one.**
   - `settings_set`, `settings_reset` and `settings_rename` are an
     Agent's tools today; reading a file's values in force is not. A
     tool to read them is added beside these, with the same refusals.
   - What an Agent may not change stays as ADR 0083 has it: the keys,
     a Harness's command and account, a New Task's mode, the browser's
     `[agents]`, sharing and the machine's file.

6. **The window says no file and no line.** _Added 2026-12-04, by Roma:
   they are noise to a Person, who comes to change a thing and close
   the settings; an Agent reads the file._
   - A row has no dot for "set in your file" and no `look.toml:125`
     beside its title. Its ↶ shows as before when the value is the
     Person's, and says the line in its tip. This changes ADR 0016,
     decision 6, in how a row shows its layer.
   - The list of sections says nothing while every file reads, and
     names the file and line of the first that does not.
   - The page has no line under it on how changes are written.
   - Where a file is, and whose copy, shows under a section, and as
     "on arc" or "on every device" at a group or a row, only while the
     window knows another machine: then it says which machine's copy
     a Person changes. With none, it is not drawn; Settings files says
     where each file is. _Amended 2026-12-06, as Roma chose._

**What it costs.** A key nobody marked is not found by looking down a
section, only by the search, the file or an Agent. That is the point,
and the foot card says so in the window.

**Order of the work.** Each step is a PR that works whole.

1. The mark, the schemas, the rule in `rowsOf`'s callers, and
   Appearance with its foot card.
2. The eleven sections, grouped, with no file names.
3. The marks of every other file, a section at a time.
4. The Agent's tool to read, and `harnesses.toml`'s keys in the search.
