import { Button } from "@banda/ui/components/button"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { SettingsIcon } from "lucide-react"
import { MachinesPopover } from "./MachinesPopover"
import { useOpen } from "./open"
import { ViewMenu } from "./ViewMenu"

/**
 * The sidebar's foot (ADR 0098, decision 21): Banda's settings and the
 * view menu, as icons with no words (Quiet went to the Bar's bell, #4436), each tooltip with its key in
 * force where it has one; on the right, with another machine, a dot for
 * each machine (decision 18), which the new window's foot has on its left
 * (#4299). The key sheet and the theme went to the
 * Banda menu, and Add Project to ✎'s menu.
 */
export function Foot() {
  const keyFor = useKeyLabel()
  const open = useOpen()
  return (
    <div className="flex items-center gap-0.5 px-1.5 pt-0.5 pb-1.5">
      <Button
        variant="ghost"
        size="icon-sm"
        className="text-muted-foreground"
        aria-label="Settings"
        title={keyFor("settings.open", "Settings")}
        onClick={() => open("settings.open")}
      >
        <SettingsIcon />
      </Button>
      <ViewMenu />
      <MachinesPopover />
    </div>
  )
}
