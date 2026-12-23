/**
 * Where the usage went (ADR 0216, decision 4): by Task, model or machine,
 * the largest first. The App that has a Task says its title, by the Slot
 * `usage.task`: Usage knows only its ID.
 */
import type { UsageTask } from "@banda/contract/harnesses"
import { Segment, Segments } from "@banda/ui/components/segments"
import { useSlot } from "@banda/ui/slots"
import type { Engine } from "@banda/contract"
import { type ReactNode, useState } from "react"
import type { Machine } from "./across"
import { type By, type Part, type pageOf, folded, whereOf } from "./usage"

/** How many lines it shows before the rest are one. */
const MOST = 5

const BYS = [
  ["task", "Task"],
  ["model", "Model"],
  ["machine", "Machine"],
] as const

export function Where({
  page,
  homes,
  by: picked,
  onBy,
}: {
  page: Pick<ReturnType<typeof pageOf>, "rows" | "measure" | "say">
  homes: ReadonlyMap<string, Machine>
  by: By
  onBy: (by: By) => void
}) {
  const [all, setAll] = useState<By>()
  const { rows, measure, say } = page
  // One machine is no question of which.
  const several = new Set(homes.values()).size > 1
  // Nor are Tasks there, for one who only reads the machine.
  const tasks = rows.some((row) => row.task)
  const bys = BYS.filter(([id]) =>
    id === "machine" ? several : id === "model" || tasks
  )
  const by = bys.some(([id]) => id === picked) ? picked : bys[0]![0]
  const parts = whereOf(
    rows,
    by,
    measure,
    (row) => homes.get(row.harness)?.name ?? ""
  )
  const { shown, rest, outside }: ReturnType<typeof folded> =
    all === by ? { shown: parts } : folded(parts, MOST)
  const line = ({ key, name, row, total, value, share }: Part) => {
    const engine = homes.get(row.harness)?.engine
    return (
      <Row key={key} share={share} amount={say(total, value)}>
        {name ??
          (row.task && engine && <TaskTitle engine={engine} task={row.task} />)}
      </Row>
    )
  }
  return (
    <section
      aria-label="Where it went"
      className="mt-4 border-t border-border pt-3.5"
    >
      <div className="mb-1.5 flex items-center justify-between gap-2">
        <h2 className="font-medium">Where it went</h2>
        <Segments aria-label="By">
          {bys.map(([id, words]) => (
            <Segment key={id} checked={by === id} onClick={() => onBy(id)}>
              {words}
            </Segment>
          ))}
        </Segments>
      </div>
      {shown.map(line)}
      {rest && (
        <Row share={rest.share} amount={say(rest.total, rest.value)}>
          <button
            type="button"
            onClick={() => setAll(by)}
            className="rounded-small text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
          >
            Other {rest.count} {by === "task" ? "Tasks" : `${by}s`}
          </button>
        </Row>
      )}
      {outside && line(outside)}
    </section>
  )
}

function TaskTitle({ engine, task }: { engine: Engine; task: UsageTask }) {
  const [fill] = useSlot("usage.task")
  return fill && task.id ? (
    <fill.Fill engine={engine} project={task.project} task={task.id} />
  ) : (
    "Task"
  )
}

function Row({
  share,
  amount,
  children,
}: {
  share: number
  amount: string
  children: ReactNode
}) {
  const percent = Math.round(share * 100)
  return (
    <div className="grid grid-cols-[minmax(0,1fr)_auto_auto] items-center gap-x-3 pt-2 tabular-nums">
      <span className="min-w-0 truncate">{children}</span>
      <span>{amount}</span>
      <span className="w-9 text-right text-meta text-muted-foreground">
        {share > 0 && percent === 0 ? "<1" : percent}%
      </span>
      <span className="relative col-span-3 mt-2 h-0.5 rounded-full bg-foreground/8">
        <span
          className="absolute inset-y-0 left-0 rounded-full bg-foreground/60"
          style={{ width: `${share * 100}%` }}
        />
      </span>
    </div>
  )
}
