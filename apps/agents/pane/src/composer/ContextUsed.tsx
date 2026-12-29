/**
 * How full the Agent's context is, from half full, in one place for a Task
 * and an Arc (ADR 0031, decision 4): a ring in the message box, with the
 * share, which gives way in a narrow box (#4538) while the ring stays.
 * Pressed, a menu says it whole, with what the session cost where the
 * Harness says it, and has what can be done about it (#5769): the
 * Harness's `/compact` and Banda's `/clear`, each only where a message
 * may start with it, and sent as if it was written.
 */
import type { Usage } from "@banda/contract/agents"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { RingMeter } from "@banda/ui/components/ring-meter"
import { MENU_KEY } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import { CONTEXT_SHARE } from "./footer"
import type { Suggested } from "./slash"
import { contextWords, costWords, shareOf, usedWords } from "./usage"

/** From this share of its context used, how full it is shows. */
const HALF_FULL = 50

/** From this share of its context used, an Agent is near the point where
 * its Harness compacts or stops: the share shows as a warning. */
const NEARLY_FULL = 80

/** What can be done about it, by the command each sends. */
const DOES = [
  { name: "compact", says: "Compact now", under: undefined },
  { name: "clear", says: "Clear", under: "Forget what was said" },
]

export function ContextUsed({
  usage,
  commands,
  disabled,
  onSend,
}: {
  usage: Usage
  /** What a message can start with. */
  commands: readonly Suggested[]
  /** Nothing can be sent now. */
  disabled: boolean
  /** Sends a command, as `/compact`. */
  onSend: (command: string) => void
}) {
  const share = shareOf(usage)
  if (share < HALF_FULL) return null
  const { cost } = usage
  const words = contextWords(usage)
  const does = DOES.filter((one) =>
    commands.some(({ name }) => name === one.name)
  )
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        title={words}
        aria-label={words}
        data-full={share >= NEARLY_FULL || undefined}
        className="flex h-7 shrink-0 items-center gap-1.5 rounded-control px-1.5 text-meta text-muted-foreground tabular-nums outline-none hover:bg-raised focus-visible:ring-2 focus-visible:ring-ring/50 aria-expanded:bg-raised data-full:text-destructive"
      >
        <RingMeter
          className="size-3.5"
          value={share}
          aria-label="Context used"
          getAriaValueText={() => words}
        />
        <span className={CONTEXT_SHARE}>{share}%</span>
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="end" className="w-62">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Context</DropdownMenuLabel>
          <Fact name="Used">{usedWords(usage)}</Fact>
          {cost && <Fact name="This session">{costWords(cost)}</Fact>}
        </DropdownMenuGroup>
        {does.length > 0 && <DropdownMenuSeparator />}
        {does.map(({ name, says, under }) => (
          <DropdownMenuItem
            key={name}
            disabled={disabled}
            onClick={() => onSend(`/${name}`)}
          >
            <span className="min-w-0">
              {says}
              {under && (
                <span className="block text-meta text-muted-foreground">
                  {under}
                </span>
              )}
            </span>
            <span className={cn(MENU_KEY, under && "self-start pt-0.5")}>
              /{name}
            </span>
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** A row that only says something. */
function Fact({ name, children }: { name: string; children: string }) {
  return (
    <div className="flex min-h-8 items-center gap-4 px-2 text-ui text-muted-foreground">
      {name}
      <span className={cn(MENU_KEY, "tabular-nums")}>{children}</span>
    </div>
  )
}
