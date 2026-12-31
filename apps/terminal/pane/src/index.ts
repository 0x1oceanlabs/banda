/** The terminal module's window part: its Pane, its actions, its widget of the
 * servers started in Banda and its section of Settings (ADR 0022, ADR
 * 0044). */
import type { ProjectId } from "@banda/contract"
import { aboutOf } from "@banda/contract/settings"
import { defineModule, scoped, zoomActions } from "@banda/ui/module"
import { paneOf } from "@banda/ui/pane"
import { NetworkIcon, TerminalIcon } from "lucide-react"
import { ServersWidget } from "./Servers"
import { TERMINAL } from "./scopes"
import { NEW_TERMINAL, terminalPane } from "./TerminalPane"
import { terminalHeader } from "./header"
import { terminalInbox, terminalWatch } from "./TerminalWatch"

export { terminalPane }
export type { Done, TerminalArgs } from "./TerminalPane"

export const terminal = defineModule({
  id: "terminal",
  engine: true,
  panes: [terminalPane],
  watches: [terminalWatch],
  inbox: terminalInbox,
  slots: [terminalHeader],
  actions: [
    {
      id: "terminal.new",
      title: "New terminal",
      icon: TerminalIcon,
      section: "Panes",
      keys: [{ code: "Enter", mod: true, more: true }],
      run: (window) => window.open(paneOf(terminalPane, NEW_TERMINAL)),
    },
    {
      // A shell's `line`, typed into a new shell of `project` beside what
      // asked: a reply's Run (ADR 0063, decision 6). The Person pressed
      // it; nothing else hands a shell a line. It declares no `args`, so
      // no line of keys.toml, the Person's or an Agent's, can carry one
      // (ADR 0071, decision 3), nor can the verb it answers (ADR 0157).
      id: "terminal.run",
      answers: "run.command@1",
      title: "Run in a terminal",
      section: "Panes",
      unlisted: true,
      run: (window, args = {}) => {
        const { line, project, copy } = args
        if (typeof line !== "string" || !line.trim()) return
        // In the Copy the Task that asked works in (ADR 0145).
        const where = typeof copy === "string" ? { copy } : {}
        window.open(
          paneOf(terminalPane, { ...NEW_TERMINAL, typed: line, ...where }),
          typeof project === "string" ? (project as ProjectId) : undefined
        )
      },
    },
    // Its own zoom, Ctrl with + − 0, as Ghostty's and kitty's.
    ...zoomActions(TERMINAL, "terminal", "the terminal", "Terminal"),
    // Find in what it printed, its scrollback too (#1833): Ctrl+Shift+F,
    // ⌘⇧F on a Mac, as Ghostty's own on Linux. Ctrl+F is the shell's, a
    // letter forward.
    scoped(TERMINAL, {
      id: "terminal.find",
      title: "Find in the terminal",
      section: "Terminal",
      keys: [{ code: "KeyF", primary: true, shift: true }],
    }),
    // From prompt to prompt, as Ghostty's keys (ADR 0161, decision 7):
    // Ctrl+Shift+PageUp and PageDown, ⌘⇧ on a Mac. By the marks Banda's
    // shell integration puts round each prompt (OSC 133). Not ⌘↑ as
    // Ghostty's on a Mac: a key is the same on every system (#2484), and
    // Super with an arrow moves the focus where Super is the mod.
    scoped(TERMINAL, {
      id: "terminal.prompt.before",
      title: "Go to the prompt before",
      section: "Terminal",
      keys: [{ code: "PageUp", primary: true, shift: true }],
    }),
    scoped(TERMINAL, {
      id: "terminal.prompt.after",
      title: "Go to the prompt after",
      section: "Terminal",
      keys: [{ code: "PageDown", primary: true, shift: true }],
    }),
  ],
  scopes: [{ id: TERMINAL, title: "Terminal" }],
  settings: {
    id: "terminal",
    title: "Terminal",
    icon: TerminalIcon,
    // Its five rows in one card.
    files: [{ name: "terminal.toml", title: "" }],
    about: aboutOf("terminal.toml"),
  },
  bar: [
    {
      id: "terminal.ports",
      name: "Ports",
      icon: NetworkIcon,
      when: "shows while a server runs",
      about:
        "The servers started in Banda: the first one's port and how many more; a click lists them.",
      Widget: ServersWidget,
    },
  ],
})
