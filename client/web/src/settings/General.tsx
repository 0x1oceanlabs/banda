/**
 * General (ADR 0016, decision 8): Banda itself, the engine the window
 * reaches, its fence around the Harnesses (ADR 0083), and where the
 * settings files are. The engine and the fence are the machine's picked
 * under "Settings for"; the folder and the Sheet stay this device's, and
 * say so beside another machine's.
 */
import { Button } from "@banda/ui/components/button"
import { useFence, useStatus } from "@banda/ui/hooks/use-status"
import { FolderOpenIcon } from "lucide-react"
import { useLookConfig } from "../look"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { FenceRow } from "./Fence"
import type { SectionProps } from "@banda/ui/settings"
import { RowFrame, Rows, Whose } from "@banda/ui/components/setting-row"
import { device } from "../boot"
export function General({ engine, there, run }: SectionProps) {
  const settingsKey = useKeyLabel()("settings.open")
  const status = useStatus(engine)
  const fence = useFence(engine)
  const folder = useLookConfig()
  // Beside another machine's rows, this device's say whose they are.
  const ours = there !== undefined && <Whose>on {THIS_COMPUTER}</Whose>
  return (
    <Rows>
      <RowFrame
        dataKey="engine"
        title="Engine"
        about="Banda's engine, which runs the Projects."
      >
        <span className="font-mono text-meta text-muted-foreground">
          {status.state === "open" ? status.engine : status.state}
        </span>
      </RowFrame>
      {fence && (
        <FenceRow
          fence={fence}
          there={there}
          onAgents={run && (() => run("settings.open", { link: "agents" }))}
        />
      )}
      <RowFrame
        dataKey="folder"
        title={<>Settings folder {ours}</>}
        about={<span className="font-mono break-all">{folder}</span>}
      >
        {device.has("open_outside") && (
          <Button
            variant="outline"
            size="sm"
            onClick={() => device.settings.reveal("")}
          >
            <FolderOpenIcon />
            Open folder
          </Button>
        )}
      </RowFrame>
      <RowFrame
        dataKey="settings"
        title={<>These settings {ours}</>}
        about={`Comes in over the tiles, from the Banda menu${settingsKey ? ` or with ${settingsKey}` : ""}; Esc, a click on the tiles or its × takes it away.`}
      >
        {null}
      </RowFrame>
    </Rows>
  )
}
