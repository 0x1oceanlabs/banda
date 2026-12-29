/**
 * The Question an Agent asks to move Tasks to another account (#2866;
 * mock A, Roma's pick of 2026-12-10): both accounts as `limits` reads
 * them, a row with a tick for each Task, and one answer that moves those
 * ticked, from their next turn. Enter or 1 moves them, Esc says no.
 */
import { useImperativeHandle, useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type { Choice, Field } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { Checkbox } from "@banda/ui/components/checkbox"
import { RingMeter } from "@banda/ui/components/ring-meter"
import { useHold } from "@banda/ui/hooks/use-hold"
import { useHarnesses } from "@banda/ui/hooks/use-harnesses"
import { cn } from "@banda/ui/lib/utils"
import { useLimitsNow } from "../thread/starts-on"
import { answersOf, plain } from "./asking"
import { EnterHint, KeyHint, useKeyOf } from "./QuestionForm"
import type { Answer } from "./Questions"
import {
  accountLine,
  accountsOf,
  moveWords,
  rowsOf,
  tasksField,
} from "./switch-ask"

export function SwitchAskBody({
  engine,
  to,
  form,
  choices,
  answering,
  onAnswer,
  enter,
}: {
  engine: Engine
  /** The account it moves them to. */
  to: string
  form?: Field[]
  choices: Choice[]
  answering: boolean
  onAnswer: Answer
  /** What Enter does from anywhere in the Pane: it moves them. */
  enter?: React.Ref<() => boolean>
}) {
  const harnesses = useHarnesses(engine)
  const { limits, now, warn } = useLimitsNow(engine)
  const field = tasksField(form)?.id
  const rows = useMemo(() => rowsOf(tasksField(form)), [form])
  const keyOf = useKeyOf()
  const [ticked, setTicked] = useState(() => rows.map((row) => row.task))
  useHold(ticked.length !== rows.length)
  const { decline, main } = answersOf(choices)
  const lines = accountsOf(rows, to).map((id) =>
    accountLine(id, harnesses, limits, now, warn)
  )
  const nameOf = (id: string) =>
    lines.find((account) => account.id === id)?.name ?? id
  const move = () => {
    if (!main || !field || ticked.length === 0 || answering) return false
    onAnswer(main.id, { [field]: ticked })
    return true
  }
  useImperativeHandle(enter, () => move)
  const tick = (task: string, on: boolean) =>
    setTicked((was) =>
      rows
        .map((row) => row.task)
        .filter((one) => (one === task ? on : was.includes(one)))
    )
  return (
    <div data-slot="switch-ask" className="flex min-w-0 flex-col gap-2 pt-1">
      <div className="grid grid-cols-[auto_auto_1fr] items-center gap-x-2.5 gap-y-1 text-meta text-muted-foreground tabular-nums">
        {lines.map((account) => (
          <div key={account.id} className="contents">
            <RingMeter
              value={account.used ?? 0}
              className={cn("size-3.5", account.warns && "text-warning")}
              aria-label={`${account.name}: ${account.used ?? "?"}% spent`}
            />
            <span className="font-medium text-foreground">{account.name}</span>
            <span className="truncate text-right">
              {account.words ?? "Not read yet"}
            </span>
          </div>
        ))}
      </div>
      <ul className="flex flex-col rounded-control border border-border">
        {rows.map((row) => {
          const on = ticked.includes(row.task)
          const id = `switch-${row.task}`
          return (
            <li
              key={row.task}
              className="flex min-h-8 items-center gap-2.5 px-2.5 py-1 not-first:border-t not-first:border-border"
            >
              <Checkbox
                id={id}
                checked={on}
                disabled={answering}
                onCheckedChange={(next) => tick(row.task, next)}
              />
              <label
                htmlFor={id}
                className={cn(
                  "min-w-0 flex-1 truncate text-ui",
                  !on && "text-muted-foreground"
                )}
              >
                {row.title}
              </label>
              <span className="shrink-0 text-meta text-muted-foreground">
                {on
                  ? "moves from its next turn"
                  : `stays on ${nameOf(row.from)}`}
              </span>
            </li>
          )
        })}
      </ul>
      <div className="mt-1 flex flex-col gap-1.5">
        {main && (
          <Button
            variant="outline"
            size="sm"
            aria-keyshortcuts={keyOf("1 Enter")}
            disabled={answering || ticked.length === 0}
            onClick={move}
            className="w-full justify-start gap-2 pr-1.5 pl-1.5"
          >
            <KeyHint>1</KeyHint>
            <span className="min-w-0 flex-1 truncate text-left">
              {moveWords(ticked.length, nameOf(to))}
            </span>
            <EnterHint />
          </Button>
        )}
        {decline && (
          <Button
            variant="outline"
            size="sm"
            aria-keyshortcuts={keyOf("Escape")}
            disabled={answering}
            onClick={() => onAnswer(decline.id)}
            className="w-full justify-start gap-2 pl-1.5 text-muted-foreground"
          >
            <KeyHint>Esc</KeyHint>
            <span className="min-w-0 flex-1 truncate text-left">
              {plain(decline.name)}
            </span>
          </Button>
        )}
      </div>
    </div>
  )
}
