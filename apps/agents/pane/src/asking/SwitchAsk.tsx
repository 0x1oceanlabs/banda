/**
 * The Question an Agent asks to move Tasks to another account (#2866;
 * mock A, Roma's pick of 2026-12-10): both accounts as `limits` reads
 * them, a row with a tick for each Task, and one answer that moves those
 * ticked, from their next turn. Enter or 1 moves them, Esc says no.
 */
import { useImperativeHandle, useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type { Choice, Field } from "@banda/contract/agents"
import { Checkbox } from "@banda/ui/components/checkbox"
import { PLATE } from "@banda/ui/components/questionnaire"
import { RingMeter } from "@banda/ui/components/ring-meter"
import { useHold } from "@banda/ui/hooks/use-hold"
import { useHarnesses } from "@banda/ui/hooks/use-harnesses"
import { cn } from "@banda/ui/lib/utils"
import { useLimitsNow } from "../thread/starts-on"
import { answersOf } from "./asking"
import { Foot } from "./Foot"
import type { Answer } from "./Questions"
import type { FormKeys } from "./QuestionForm"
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
  marked,
  answering,
  onAnswer,
  enter,
}: {
  engine: Engine
  /** The account it moves them to. */
  to: string
  form?: Field[]
  choices: Choice[]
  /** A number in the message box marks its one answer. */
  marked: boolean
  answering: boolean
  onAnswer: Answer
  /** What Enter does from anywhere in the Pane: it moves them. */
  enter?: React.Ref<FormKeys>
}) {
  const harnesses = useHarnesses(engine)
  const { limits, now, warn } = useLimitsNow(engine)
  const field = tasksField(form)?.id
  const rows = useMemo(() => rowsOf(tasksField(form)), [form])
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
  useImperativeHandle(enter, () => ({
    enter: move,
    marked,
    has: (place) => place === 0,
    giveMarked: move,
  }))
  const tick = (task: string, on: boolean) =>
    setTicked((was) =>
      rows
        .map((row) => row.task)
        .filter((one) => (one === task ? on : was.includes(one)))
    )
  return (
    <div data-slot="switch-ask" className="mt-2 flex min-w-0 flex-col gap-3">
      <div className="grid grid-cols-[auto_auto_1fr] items-center gap-x-2 gap-y-1 text-meta text-muted-foreground tabular-nums">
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
      <ul className="flex flex-col gap-2">
        {rows.map((row) => {
          const on = ticked.includes(row.task)
          const id = `switch-${row.task}`
          return (
            <li key={row.task}>
              <label
                htmlFor={id}
                data-checked={on || undefined}
                className={cn(PLATE, "items-center")}
              >
                <Checkbox
                  id={id}
                  checked={on}
                  disabled={answering}
                  onCheckedChange={(next) => tick(row.task, next)}
                />
                <span className="min-w-0 flex-1 truncate font-medium">
                  {row.title}
                </span>
                <span className="shrink-0 text-meta text-muted-foreground">
                  {on
                    ? "moves from its next turn"
                    : `stays on ${nameOf(row.from)}`}
                </span>
              </label>
            </li>
          )
        })}
      </ul>
      <div className="mt-1">
        <Foot
          decline={decline}
          main={
            main && {
              choice: main,
              name: moveWords(ticked.length, nameOf(to)),
              key: "1",
              off: ticked.length === 0,
              onClick: move,
            }
          }
          marked={marked ? main : undefined}
          answering={answering}
          onAnswer={(choice) => onAnswer(choice.id)}
        />
      </div>
    </div>
  )
}
