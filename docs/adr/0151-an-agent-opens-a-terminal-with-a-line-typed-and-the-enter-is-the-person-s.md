---
status: accepted
date: 2026-12-04
---

# An Agent opens a terminal with a line typed, and the Enter is the Person's

_It amends ADR 0032 (decision 3: the kinds an Agent opens). Code is cited
from main at `be6f84e9`._

ADR 0032 lets an Agent open only the kinds of Pane that show, and run
nothing as the Person: "a terminal runs the Person's shell", so "an
Agent that could open one could run anything as its Person". The rule
is held in `platform/tiling/src/agent.rs`: a kind an Agent opens is an
`AgentPane`, and the terminal declares none.

On 2026-12-04 an Agent behind the fence needed `sudo ufw allow …` run.
It wrote to Roma: "open a terminal in Banda yourself and paste this".
A reply's Run (ADR 0063, decision 6) does that for a one-line block in
a shell's language, and since #2124 the brief tells an Agent so. Run
needs the Person to be reading the Task, though. Roma: an Agent should
be able to open the terminal itself.

What ADR 0032 guards is who starts the command, not who writes it. Run
already runs words an Agent wrote: the Person's click is the gesture
(ADR 0083, decision 3). A line that waits at the prompt for the
Person's Enter is the same: the Agent writes, the Person starts.

Roma chose on 2026-12-04: the line is typed and not run, and the Enter
is his.

**Decision.**

1. **An Agent opens a terminal with one arg, `line`.**
   - `open_pane` takes `terminal.terminal` with `{"line": "<a shell's
     line>"}` and nothing else. The terminal's other args (`terminal`,
     `title`, `shell`, `done`, `typed`, `copy`) stay the Person's and
     the window's: `done` and `typed` run something, so an Agent that
     gave them would act as its Person.
   - It is a new shell of the Person's, in the Agent's Project, on the
     machine the Project is on, placed as any Pane an Agent opens
     (ADR 0110). It runs outside the fence, as every terminal does.
   - An Agent opens no terminal without a line: an empty one is
     `terminal.new` through `act` (ADR 0127), as before.

2. **The line is typed at the prompt and never run.**
   - The engine types the line, with no Enter, into the shell the
     Pane's first open starts, once that shell stands at its prompt.
     One writer: the Pane's shell takes the Pane's ID, so every window
     of the machine that shows the Pane opens the one shell, and the
     engine types a terminal's line once while it runs. The Pane then
     forgets the line, as it forgets Run's (`typed`): a reload or a
     reconnect types nothing.
   - The engine refuses a line that could run or hide something by
     itself: an empty one, one over 1000 characters, and one with a
     control character (a line break, a tab, an escape) or a character
     that reorders or hides text (Unicode's bidi and zero-width
     controls). What is left is letters a shell only shows until Enter.
   - So nothing of the Agent's reaches the shell after the first prompt,
     and nothing before the Person's Enter runs.

3. **The Person sees whose line it is.**
   - The Pane takes no focus and carries the mark of a Pane an Agent
     opened until the Person looks (ADR 0032, decision 3), so an Enter
     meant for another Pane cannot land in it.
   - Until the Person types in it, the Pane says that an Agent typed
     the line and that Enter runs it. Whose Agent, its place says: it
     opens beside its Task, in the Task's Group.

4. **An Agent types into no terminal that is open.**
   - A terminal the Person opened, or one an Agent opened before, takes
     nothing more from an Agent: `terminal.write` stays refused to it.
     Typing into a running terminal needs the rules of #465 (after the
     Person's quiet, never into a dialog) and a decision of its own.
   - An Agent reads no terminal's screen either. What the command
     printed, the Person tells it, or it checks the effect itself.

5. **An Agent's own terminal is seen as its line.** `panes` shows an
   Agent the terminals of its Project with their title alone; the IDs
   are of no use to it.

**Consequences.**

- An Agent can hand its Person a command without the Person finding the
  reply: the terminal is there, marked, with the line in it.
- The fence holds as before: the command runs only by the Person's key.
  What changes is that a careless Enter in a Pane the Person looks at
  now runs an Agent's words, as a careless click on Run does. The note
  of decision 3 is what answers that.
- The brief and the skill say when to use which: Run for a reply the
  Person reads, `open_pane` when they may not be reading.

- Until a shell marks its prompt (OSC 133, #1833's step 4), the engine
  takes a prompt to stand once the shell printed and went quiet. A
  shell that asks a question as it starts gets the line as its answer.

**Not now.** A line run with no Enter, by an allowance of the Project's
(it would be a part of ADR 0112's access). An Agent that waits for the
command's end and reads its output (#465). More than one line.
