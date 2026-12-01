/**
 * The row of a machine's browser for Agents in Settings → Browser (ADR
 * 0132, decision 2): where its setup is, and one button, which opens the
 * setups' sheet (ADR 0140, decisions 6 and 7). The engine runs the setup;
 * closed, the sheet stops nothing.
 */
import { useEffect, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Setup } from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import { Group } from "@banda/ui/components/setting-row"
import { SetupSheet } from "@banda/ui/components/setup-sheet"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { TONE } from "@banda/ui/lib/setup"
import { cn } from "@banda/ui/lib/utils"
import type { SectionProps } from "@banda/ui/settings"
import { CircleCheckIcon, GlobeIcon } from "lucide-react"
import { footOf, headOf, rowOf } from "./setup"

/**
 * The setup as `engine`'s machine says it, followed while it changes;
 * none before its first answer, and none from an engine that refuses it,
 * as one from before the setup does. The browser's methods are a
 * Project's, and the setup is the machine's: any Project of it answers
 * the same, so `project` is whichever it has.
 */
function useSetup(
  engine: Engine,
  project: ProjectId | undefined
): Setup | undefined {
  const [held, setHeld] = useState<{ engine: Engine; setup?: Setup }>()
  useEffect(() => {
    if (!project) return
    const stop = engine.stream(
      project,
      "browser.setup_watch",
      {},
      (setup) => setHeld({ engine, setup }),
      () => setHeld({ engine })
    )
    // What the Person did in a terminal is found when they come back:
    // asked, the engine tells its watchers.
    const again = () => {
      engine.call("browser.setup", {}, { project }).catch(() => {})
    }
    window.addEventListener("focus", again)
    return () => {
      stop()
      window.removeEventListener("focus", again)
    }
  }, [engine, project])
  return project && held?.engine === engine ? held.setup : undefined
}

export function BrowserSetup({ engine }: SectionProps) {
  const { listed } = useProjects(engine)
  const project =
    listed.state === "ready"
      ? listed.value.find((one) => !one.missing)?.id
      : undefined
  const setup = useSetup(engine, project)
  const [open, setOpen] = useState(false)
  if (!setup || !project) return null
  const words = rowOf(setup)
  const ask = (method: "browser.setup_start" | "browser.setup_cancel") =>
    engine.call(method, {}, { project })
  return (
    <Group>
      <div className="flex items-center gap-3 px-4 py-3">
        <GlobeIcon
          aria-hidden
          className="size-4 shrink-0 text-muted-foreground"
        />
        <div className="min-w-0 flex-1">
          <p className="text-ui font-medium">Browser for Agents</p>
          <p
            className={cn(
              "truncate text-meta text-muted-foreground",
              words.tone && TONE[words.tone]
            )}
          >
            {words.line}
          </p>
        </div>
        {words.button ? (
          <Button
            size="xs"
            variant={setup.running ? "outline" : "default"}
            aria-label={`${words.button}: the browser for Agents`}
            onClick={() => setOpen(true)}
          >
            {words.button}
          </Button>
        ) : (
          setup.ready && (
            <CircleCheckIcon
              aria-hidden
              className="size-4 shrink-0 text-muted-foreground"
            />
          )
        )}
      </div>
      {open && (
        <SetupSheet
          icon={<GlobeIcon className="size-5" />}
          head={headOf(setup)}
          setup={setup}
          open
          onOpenChange={setOpen}
          start={words.button ?? "Set up"}
          onStart={() => ask("browser.setup_start")}
          onStop={() => ask("browser.setup_cancel")}
          foot={footOf(setup)}
        />
      )}
    </Group>
  )
}
