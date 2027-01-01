import { type ArgsSchema, takes } from "./module"

/** A verb's or an action's `whole`: its Quick Look over the whole window,
 * as a chat's blocks open (#3671). */
export const WHOLE = {
  flag: "true, in Quick Look: over the whole window, as from a chat",
} as const

/**
 * One of Banda's verbs (ADR 0157): an outcome asked for without naming
 * who gives it, as a new Task. An action says the verb it answers
 * (`Action.answers`), and who asks says the verb where it would say an
 * action's id.
 */
type Intent = {
  /** What it asks for, in a line. */
  asks: string
  /** What it takes: the action that answers declares these as its own,
   * or none, where only a part of the window may hand it args. */
  args: ArgsSchema
}

/**
 * Banda's verbs, each `verb.noun@major` (ADR 0157, decision 2). A verb is
 * a promise: its name and args are kept while someone asks it, and what
 * would break who asks is a new major, a line of its own. A new verb
 * comes with the first action that answers it.
 */
export const INTENTS = {
  "new.task@1": {
    asks: "A new Task",
    args: takes({
      project: "the Project it starts in, by its ID",
      ask: "what to write to its Agent first",
      harness: "the Harness it starts on",
      place: "drawer: it opens in the drawer, in place of what the drawer held",
    }),
  },
  "new.arc@1": {
    asks: "A new Arc, its first message for the Person to write",
    args: takes({ project: "the Project it hears and lives in" }),
  },
  "make.arc@1": {
    asks: "A Task made an Arc, or an Arc a Task again",
    args: takes(
      {
        project: "the Project of the Task",
        task: "the Task's id",
        arc: { flag: "true makes it an Arc, false a Task again" },
        hears: "the one Project whose Tasks wake it; none for every Project",
      },
      ["project", "task", "arc"]
    ),
  },
  "place.draft@1": {
    asks: "A Project just added, for the new Task or Arc it was added for",
    args: takes(
      {
        draft: "the draft, by the key its page gave `project.add`",
        project: "the Project, by its ID",
        host: "the other machine it is on, by its key; none for this one",
      },
      ["draft", "project"]
    ),
  },
  "draft.message@1": {
    asks: "Words in a Task's composer, for the Person to read and send",
    args: takes({
      project: "the Project of the Task",
      task: "the Task they are written to; none for a New Task",
      text: "the words, put before what its composer holds",
    }),
  },
  "run.command@1": {
    asks: "A line typed into a new shell, for the Person to run",
    args: takes({
      line: "the line, typed and not run",
      project: "the Project the shell starts in",
      copy: "the Copy of the Project it starts in, as a Task's",
    }),
  },
  "show.file@1": {
    asks: "A file shown in Banda, at a line, or in Quick Look",
    args: takes(
      {
        file: "the file's absolute path",
        project: "the Project it is in",
        line: { number: "the line to show, from 1" },
        peek: { flag: "true: in Quick Look, over the desk" },
        whole: WHOLE,
      },
      ["file"]
    ),
  },
  "show.diagram@1": {
    asks: "A Mermaid diagram drawn whole, in Quick Look or as a Pane",
    args: takes(
      {
        source: "the diagram's Mermaid source",
        project: "the Project it is shown in",
        peek: { flag: "true: in Quick Look, over the desk" },
        whole: WHOLE,
      },
      ["source"]
    ),
  },
  "setup.agent@1": {
    asks: "Agent setup of a Harness's entry, which installs what it lacks, as Git",
    args: takes(
      {
        project: "the Project whose machine it is set up on",
        harness:
          "the entry, as harnesses.toml names it; none, the one a new Task starts on",
      },
      ["project"]
    ),
  },
} satisfies { [verb: string]: Intent }

/** A verb of Banda's, by its name. */
export type Verb = keyof typeof INTENTS

/** What a verb reads as, whether Banda has it or not: `show.file@1`. */
export const VERB = /^[a-z]+(?:\.[a-z-]+)+@\d+$/
