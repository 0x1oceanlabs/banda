/**
 * What the browser shows where this window's pages run without Chromium's
 * sandbox (`protection.ts`): a quiet line over the Person's own page, which
 * Dismiss puts away on this device, and a row in Settings → Browser, there
 * while it is so, with the step that brings it back. The pages open as
 * ever. Nothing where the window has its sandbox, and in a browser.
 */
import type { WindowStep } from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import { Copyable } from "@banda/ui/components/copyable"
import { Group, Keyed } from "@banda/ui/components/setting-row"
import { useShellProject } from "@banda/ui/hooks/use-projects"
import { useOlder } from "@banda/ui/hooks/use-status"
import { kept } from "@banda/ui/lib/kept"
import type { SectionProps } from "@banda/ui/settings"
import { PlayIcon, ShieldAlertIcon, XIcon } from "lucide-react"
import { useMissing, usePageKeys } from "./host"
import { PROTECTION_KEY, PROTECTION_TITLE, protectionWords } from "./protection"

/** What the line said as the Person put it away on this device, by the
 * step's state: one that asks for the restart, put away, does not keep a
 * later one from asking for the step. */
const dismissed = kept(
  "banda.browser.protection-dismissed",
  (value): value is true => value === true
)

/** What the line over the Person's page says; none where there is none. */
export function useProtectionLine(): WindowStep | undefined {
  const step = useMissing()
  const away = dismissed.use()
  return step && !away[step.state] ? step : undefined
}

/** The line over the Person's page: what is missing, and the way to its
 * row, where there is something to do there. */
export function ProtectionLine({
  step,
  onShow,
}: {
  step: WindowStep
  onShow?: () => void
}) {
  return (
    <div
      role="group"
      aria-label="Protection"
      className="flex shrink-0 items-center gap-2 border-b bg-tile py-1.5 pr-1.5 pl-3 text-ui"
    >
      <ShieldAlertIcon className="size-3.75 shrink-0 text-muted-foreground" />
      <span className="min-w-0 flex-1">
        <span className="font-[550]">{PROTECTION_TITLE}</span>{" "}
        <span className="text-muted-foreground">
          {protectionWords(step).says}
        </span>
      </span>
      {step.state === "needed" && onShow && (
        <Button variant="outline" size="xs" onClick={onShow}>
          Show how
        </Button>
      )}
      <Button
        variant="ghost"
        size="icon-xs"
        className="text-muted-foreground"
        aria-label="Dismiss"
        title="Dismiss"
        onClick={() => dismissed.put(step.state, true)}
      >
        <XIcon />
      </Button>
    </div>
  )
}

/** The row in Settings → Browser, of this device's window: none in the
 * settings of another machine. */
export function ProtectionRow(props: SectionProps) {
  // Main says what it found before this window's first browser Pane.
  usePageKeys()
  const step = useMissing()
  if (!step || props.on !== undefined) return null
  return <Row step={step} {...props} />
}

function Row({ step, engine, run }: SectionProps & { step: WindowStep }) {
  const project = useShellProject(engine)
  const older = useOlder(engine)
  const line = step.state === "needed" && !older ? step.line : undefined
  // A shell of a Project here takes it; with none, or in a dialog of the
  // settings, it is copied.
  const start =
    line && run && project !== undefined
      ? () => run("run.command@1", { line, project })
      : undefined
  const { says, how } = protectionWords(
    step,
    older ? "older" : start ? "row" : "person"
  )
  return (
    <Group>
      <Keyed
        dataKey={PROTECTION_KEY}
        className="flex items-start gap-3 px-4 py-3"
      >
        <ShieldAlertIcon
          aria-hidden
          className="mt-0.5 size-4 shrink-0 text-muted-foreground"
        />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <p className="text-ui font-medium">{PROTECTION_TITLE}</p>
          <p className="text-meta text-muted-foreground">{says}</p>
          {how && <p className="text-meta text-muted-foreground">{how}</p>}
          {line && (
            <Copyable text={line} label="Copy the command">
              {start && (
                <Button size="xs" onClick={start}>
                  <PlayIcon data-icon="inline-start" />
                  Run
                </Button>
              )}
            </Copyable>
          )}
        </div>
      </Keyed>
    </Group>
  )
}
