/**
 * What the terminal shows of itself in the Tiling's Slot `pane.header`
 * (ADR 0161, decision 5; ADR 0062, decision 17): its Mark, in its
 * Pane's header in the icon's place, while it calls its Person or its
 * program says it works; and on its tile in the Overview, with what it
 * calls for. The Slot gives the Pane alone: the terminal finds what its
 * Pane says it is called now itself (`calling.ts`).
 */
import { ThreadMark } from "@banda/ui/components/banda-mark"
import type { Filler, HeaderProps } from "@banda/ui/slots"
import { useSaid } from "./calling"
import { type TerminalArgs, terminalPane } from "./TerminalPane"

function TerminalHeader(props: HeaderProps) {
  const terminal =
    props.pane.kind === terminalPane.kind
      ? ((props.pane.args as TerminalArgs).terminal ?? undefined)
      : undefined
  const said = useSaid(terminal)
  if (terminal === undefined || !said?.mark) return null
  const listed = { id: terminal, mark: said.mark }
  switch (props.at) {
    case "start":
      return <ThreadMark listed={listed} />
    case "overview":
      return (
        <>
          <ThreadMark listed={listed} className="size-3.5" />
          {props.calling && said.says && (
            <span className="min-w-0 truncate">{said.says}</span>
          )}
        </>
      )
    default:
      return null
  }
}

/** A terminal's Mark, on its Pane's header and its tile in the Overview. */
export const terminalHeader: Filler<"pane.header"> = {
  id: "terminal.mark",
  slot: "pane.header",
  Fill: TerminalHeader,
}
