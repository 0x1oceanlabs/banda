/**
 * "Who" in a started Thread's row (ADR 0114, decision 4): the account it
 * runs on, by its emblem alone, and its use once past the warning. Its
 * menu, {@link WhoMenu}: its Harness's accounts, which go on in the same
 * session at one click, then the other Harnesses, handed off to after a
 * question above the Message box; below them, the Person's logins on
 * their other machines that the Task's lacks, each to sign in there (ADR
 * 0167, decision 2). It draws {@link Who} and says what was picked.
 */
import { useContext, useState } from "react"
import type { Engine } from "@banda/contract"
import type { LoginElsewhere } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import { Emblem } from "@banda/ui/components/emblem"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { RingMeter } from "@banda/ui/components/ring-meter"
import { arcClock as clock } from "../thread/arc-words"
import { MENU_BUTTON, MENU_LABEL, MENU_SEPARATOR } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import { useSlot } from "@banda/ui/slots"
import { elsewhereEmblem, elsewhereKey } from "@banda/ui/hooks/use-harnesses"
import { CheckIcon } from "lucide-react"
import { Docked } from "../entries/parts/Card"
import type { Move } from "../thread/moves"
import {
  FOOTER_CONTROL,
  FoldRow,
  Folded,
  foldSide,
  WARNED_SIGN,
  useFoldAlign,
} from "./footer"
import { useAccounts } from "../harnesses"
import type { Who, WhoGroup, WhoRow } from "./who"

export function WhoPicker({
  who,
  engine,
  on,
  there,
  disabled,
  onPick,
}: {
  who: Who
  /** The Task's machine's engine, and that machine's name. */
  engine: Engine
  on: string
  /** Its name again, when it is another than this window's. */
  there?: string
  disabled: boolean
  /** An account of the Thread's Harness, or another Harness's. */
  onPick: (move: Move) => void
}) {
  const [open, setOpen] = useState(false)
  // What the Task's machine says the Person's other machines hold, and
  // it does not (ADR 0174).
  const accounts = useAccounts(engine)
  const away = accounts?.elsewhere ?? []
  const [signing, setSigning] = useState<LoginElsewhere>()
  const signsIn = useSlot("task.signin_elsewhere")
  const { now } = who
  const name = now.move.harness.name
  const fold = useContext(Folded)
  const align = useFoldAlign(fold)
  const pick = (row: WhoRow) => {
    setOpen(false)
    onPick(row.move)
    fold?.()
  }
  const label = `Account: ${name}${now.warns ? `, ${now.used}% used` : ""}`
  const used = now.warns && (
    <span className="text-warning tabular-nums">{now.used}%</span>
  )
  return (
    <>
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger
          disabled={disabled}
          aria-label={label}
          render={
            fold ? (
              <FoldRow icon={<Emblem of={now.move.harness} />} name="Account" />
            ) : (
              <Button
                variant="ghost"
                size="sm"
                // Under the box, its sign under the +, the model's name under
                // the words ({@link UNDER}): 6 with its edge, the sign's 16,
                // and 16 on to the model's words.
                className={cn(
                  "min-w-0",
                  FOOTER_CONTROL,
                  "px-1.5 in-data-[slot=composer-under]:pr-1 in-data-[slot=composer-under]:pl-1.25"
                )}
                title={[name, now.about, now.warns && `${now.used}% used`]
                  .filter(Boolean)
                  .join(" · ")}
              />
            )
          }
        >
          {fold ? (
            <>
              {name} {used}
            </>
          ) : (
            <>
              <Emblem
                of={now.move.harness}
                className={cn(
                  "in-data-[slot=composer-under]:size-4",
                  used && WARNED_SIGN
                )}
              />
              {used}
            </>
          )}
        </PopoverTrigger>
        <PopoverContent
          side={foldSide(fold)}
          align={align}
          className="w-80 gap-0 p-1"
        >
          <WhoMenu groups={who.groups} onPick={pick} />
          {away.length > 0 && (
            <AwayGroup
              away={away}
              on={on}
              onPick={(one) => {
                setOpen(false)
                setSigning(one)
                fold?.()
              }}
            />
          )}
        </PopoverContent>
      </Popover>
      {signing &&
        accounts &&
        signsIn.map(({ id, Fill }) => (
          <Fill
            key={id}
            engine={engine}
            accounts={accounts}
            away={signing}
            on={on}
            there={there}
            onClose={() => setSigning(undefined)}
          />
        ))}
    </>
  )
}

/** The logins the Task's machine lacks, quiet, each with the sign-in on
 * it that brings it there. */
function AwayGroup({
  away,
  on,
  onPick,
}: {
  away: readonly LoginElsewhere[]
  on: string
  onPick: (one: LoginElsewhere) => void
}) {
  return (
    <div role="group" aria-label="On other machines">
      <div className={MENU_SEPARATOR} />
      <Heading>On other machines</Heading>
      {away.map((one) => (
        <button
          key={elsewhereKey(one)}
          type="button"
          className={MENU_BUTTON}
          onClick={() => onPick(one)}
        >
          <span aria-hidden className="contents">
            <Emblem of={elsewhereEmblem(one)} className="opacity-50" />
          </span>
          <span className="flex min-w-0 flex-1 items-baseline gap-2 text-muted-foreground">
            <span className="shrink-0">{one.name}</span>
            <span className="truncate text-meta">on {one.on.join(", ")}</span>
          </span>
          <span className="shrink-0 text-meta text-primary">
            Sign in on {on}
          </span>
        </button>
      ))}
    </div>
  )
}

/** The menu of accounts, in groups: a started Task's, and a new one's in
 * its phrase (ADR 0114, decisions 2 and 4). */
export function WhoMenu({
  groups,
  onPick,
}: {
  groups: readonly WhoGroup[]
  onPick: (row: WhoRow) => void
}) {
  return groups.map((group, i) => (
    <div key={group.title} role="group" aria-label={group.title}>
      {i > 0 && <div className={MENU_SEPARATOR} />}
      <Heading>{group.title}</Heading>
      {group.rows.map((row) => (
        <Row key={row.move.harness.id} row={row} onPick={onPick} />
      ))}
      {group.note && <Note>{group.note}</Note>}
    </div>
  ))
}

function Heading({ children }: { children: React.ReactNode }) {
  return <div className={MENU_LABEL}>{children}</div>
}

function Note({ children }: { children: React.ReactNode }) {
  return (
    <p className="px-2 pt-0.5 pb-1.5 pl-7.5 text-meta text-muted-foreground">
      {children}
    </p>
  )
}

function Row({ row, onPick }: { row: WhoRow; onPick: (row: WhoRow) => void }) {
  const { move, about, used, warns, out, idle } = row
  return (
    <button
      type="button"
      disabled={idle}
      aria-current={move.on || undefined}
      className={MENU_BUTTON}
      onClick={() => onPick(row)}
    >
      {/* Beside its name, the emblem only decorates the row. */}
      <span aria-hidden className="contents">
        <Emblem of={move.harness} className={cn(out && "opacity-50")} />
      </span>
      <span className="flex min-w-0 flex-1 items-baseline gap-2">
        <span
          className={cn("shrink-0 font-medium", out && "text-muted-foreground")}
        >
          {move.harness.name}
        </span>
        {about && (
          <span className="truncate text-meta text-muted-foreground">
            {about}
          </span>
        )}
      </span>
      <span
        className={cn(
          "flex shrink-0 items-center gap-1.5 text-meta text-muted-foreground tabular-nums",
          warns && "text-warning"
        )}
      >
        {out ? (
          out.until === undefined ? (
            "out"
          ) : (
            `back at ${clock(out.until)}`
          )
        ) : used === undefined ? null : (
          <>
            <RingMeter value={used} className="size-3" />
            {used}%
          </>
        )}
      </span>
      <CheckIcon
        className={cn("text-foreground", !move.on && "invisible")}
        aria-hidden
      />
    </button>
  )
}

/** The question a handoff to another Harness asks first, docked above the
 * Message box (ADR 0114, decision 4; ADR 0078, decision 5). */
export function Handoff({
  move,
  onStay,
  onHandOff,
}: {
  move: Move
  onStay: () => void
  onHandOff: () => void
}) {
  const to = move.harness.short
  return (
    <Docked
      label={`Hand this Task to ${to}?`}
      className="flex flex-col gap-2 p-3"
      onKeyDown={(event) => {
        if (event.key === "Escape") onStay()
      }}
    >
      <div className="flex items-center gap-1.5 text-meta font-semibold">
        <Emblem of={move.harness} />
        Hand this Task to {to}?
      </div>
      <p className="text-muted-foreground">
        {move.back
          ? `${to} goes on with its own session of this Task, and reads only what came after it.`
          : `${to} reads this Task's history and goes on from here, in a session of its own.`}
      </p>
      <div className="flex justify-end gap-1.5">
        <Button variant="ghost" size="sm" onClick={onStay}>
          Stay
        </Button>
        <Button size="sm" autoFocus onClick={onHandOff}>
          Hand off
        </Button>
      </div>
    </Docked>
  )
}
