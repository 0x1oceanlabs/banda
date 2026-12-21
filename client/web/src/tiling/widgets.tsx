/** The Window keeps a way to restore an arrangement set aside on start. */
import type { Widget, WidgetProps } from "@banda/ui/module"
import { ArchiveRestoreIcon } from "lucide-react"
import { useContext } from "react"
import { AsidePill } from "./AsidePill"
import { AsideContext } from "./kept"
import { ASIDE } from "./widget-ids"

/** The pill, while the workspaces are set aside (ADR 0039, decision 2):
 * what it takes, draws and runs is written at the top of `AsidePill.tsx`. */
function AsideWidget({ engine }: WidgetProps) {
  const aside = useContext(AsideContext)
  return aside ? <AsidePill engine={engine} aside={aside} /> : null
}

export const asideWidget: Widget = {
  id: ASIDE,
  name: "Workspaces set aside",
  icon: ArchiveRestoreIcon,
  when: "shows only after a start that went wrong",
  about:
    "Says the workspaces are set aside after a start that went wrong, and brings them back.",
  Widget: AsideWidget,
  // No action brings the workspaces back, only its button: it stays.
  compact: true,
}
