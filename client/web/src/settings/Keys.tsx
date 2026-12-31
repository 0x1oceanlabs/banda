/**
 * Keys (ADR 0016; ADR 0005, decision 11): the lines of the Person's
 * `keys.toml`, each a key and the action it runs, in the frame every row
 * has. A line takes another key where it is, or ↶ takes it out. Every
 * action and all its keys are the key sheet's, Alt+K in the window (ADR
 * 0017, decision 9), so there is one list of keys; this opens it there.
 * `banda settings` writes the file and checks the key, and the look
 * brings the keys back to the window.
 */
import { useEffect, useState } from "react"
import type { Bind } from "@banda/contract/look"
import { Button } from "@banda/ui/components/button"
import { Card } from "@banda/ui/components/card"
import { Kbd } from "@banda/ui/components/kbd"
import { useWrite } from "@banda/ui/hooks/use-write"
import { keyLabel, keyText, keyToBind } from "@banda/ui/lib/keys"
import { KeyboardIcon } from "lucide-react"
import { bindPath, KEYS_FILE, RESET_KEY } from "../actions/actions"
import { runs, useLookKeys } from "../window/keys"
import { ModCard } from "./Mod"
import { RowFrame } from "@banda/ui/components/setting-row"
import { device } from "../boot"
import { onThisDevice, openedEngine, type SettingsRenamer } from "./write"
import { useMay } from "./machine-settings"

export function Keys() {
  const keys = useLookKeys()
  // What of keys.toml the Person may not change here, as the engine says.
  const may = useMay(openedEngine(), [KEYS_FILE])
  const binds = may(KEYS_FILE, "binds")
  // The line that waits for a key, if one does: one at a time.
  const [asking, setAsking] = useState<string>()
  return (
    <div className="flex flex-col gap-6">
      <ModCard refused={may(KEYS_FILE, "mod")} />
      <div className="flex flex-col gap-2">
        <div className="flex items-center gap-3 px-3">
          <p className="flex-1 text-meta text-muted-foreground">
            Choose an action in the key sheet, press Tab, then Add a key. Assign
            a key to another action to change what it runs. Change or reset your
            keys below.
          </p>
          <Button
            variant="outline"
            size="sm"
            onClick={() => device.menu.open("actions")}
          >
            <KeyboardIcon />
            Open the key sheet
          </Button>
        </div>
        <Card className="gap-0 divide-y py-0">
          {keys.binds.length === 0 ? (
            <p className="px-3 py-3 text-ui text-muted-foreground">
              No keys of your own: Banda's are all there are.
            </p>
          ) : (
            keys.binds.map((bind) => {
              const path = bindPath(bind)
              return (
                <Line
                  key={path}
                  bind={bind}
                  action={runs(bind, keys.actions)}
                  settings={binds ? undefined : onThisDevice}
                  asking={asking === path}
                  ask={(on) => setAsking(on ? path : undefined)}
                />
              )
            })
          )}
        </Card>
        {binds && (
          <p className="px-3 text-meta text-muted-foreground">{binds}</p>
        )}
        <p className="px-3 text-meta text-muted-foreground">
          <Kbd>{keyLabel(RESET_KEY)}</Kbd> brings the window's own keys back
          until keys.toml changes, and opens this page. No file binds it.
        </p>
      </div>
    </div>
  )
}

/** One line: its key, what it runs, and where it is. */
function Line({
  bind,
  action,
  settings,
  asking,
  ask,
}: {
  bind: Bind
  action?: string
  /** How it is written; none where the Person may not change it. */
  settings?: SettingsRenamer
  /** It waits for the next key pressed. */
  asking: boolean
  ask: (on: boolean) => void
}) {
  const { refused, write } = useWrite({ against: bind })

  // While it asks, the next key pressed is the line's: the line takes it
  // where it is, its action and comment kept. Esc stops.
  useEffect(() => {
    if (!asking || !settings) return
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault()
      event.stopPropagation()
      if (event.key === "Escape") return ask(false)
      const pressed = keyToBind(event)
      if (!pressed) return
      ask(false)
      if (keyText(pressed) === bind.text) return
      write(settings.rename(KEYS_FILE, bindPath(bind), keyText(pressed)))
    }
    window.addEventListener("keydown", onKey, { capture: true })
    return () => window.removeEventListener("keydown", onKey, { capture: true })
  }, [asking, ask, settings, bind, write])

  return (
    <RowFrame
      dataKey={bind.scope ? bindPath(bind) : bind.text}
      title={
        action ? (
          <span>
            <span className="font-normal">runs</span>{" "}
            <span className="font-mono text-meta">{action}</span>
          </span>
        ) : (
          <span className="font-normal text-muted-foreground">
            {bind.action ? "Line ignored" : "goes to the Pane"}
          </span>
        )
      }
      file={KEYS_FILE}
      from={{ layer: "file", line: bind.line }}
      onReset={
        settings && (() => write(settings.reset(KEYS_FILE, bindPath(bind))))
      }
      wrong={refused}
    >
      {!settings ? (
        <Kbd>{keyLabel(bind)}</Kbd>
      ) : (
        <Button
          variant="outline"
          size="sm"
          className="min-w-28"
          aria-label={`Change ${bind.text}`}
          title="Press another key for this line"
          // While it asks, it takes every key, the window's own too.
          data-takes-keys={asking ? "" : undefined}
          onClick={() => ask(!asking)}
        >
          {asking ? (
            <span className="text-muted-foreground">Press a key…</span>
          ) : (
            <Kbd>{keyLabel(bind)}</Kbd>
          )}
        </Button>
      )}
    </RowFrame>
  )
}
