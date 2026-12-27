/**
 * The one row (ADR 0016, decision 4): any key of any file, drawn from its
 * schema; what it is now and where that comes from beside it (decision 6);
 * and a ↶ for a key the Person's file sets. A change applies at once:
 * the section's writer writes it (a key of the machine's through the
 * engine of the machine shown, the rest through this machine's;
 * ADR 0106, step 5b), and the look brings it back.
 */
import type { JsonValue } from "@banda/contract"
import type { Problem } from "@banda/contract/look"
import { type Row, type Setting, tomlOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import { Input } from "@banda/ui/components/input"
import {
  Choice,
  Many,
  RowFrame,
  wordsOf,
} from "@banda/ui/components/setting-row"
import { Slider } from "@banda/ui/components/slider"
import { Switch } from "@banda/ui/components/switch"
import { Textarea } from "@banda/ui/components/textarea"
import { useWrite } from "@banda/ui/hooks/use-write"
import { cn } from "@banda/ui/lib/utils"
import type { CustomRow, SettingsWriter } from "@banda/ui/settings"
import { FileCogIcon } from "lucide-react"
import { type ReactNode, useEffect, useRef, useState } from "react"
import { onThisDevice } from "./write"
import { Stands } from "./SwitchRow"
import { withRefused } from "./machine-settings"
import { device } from "../boot"

export function SettingRow({
  row,
  setting,
  problems,
  Custom,
  plain = false,
  writer = onThisDevice,
  here = true,
  where,
  refused: still,
}: {
  row: Row
  setting?: Setting
  /** How it is written: to this device's file, or a key of the
   * machine's through its engine. */
  writer?: SettingsWriter
  /** Its file is this computer's, to open here: not another machine's. */
  here?: boolean
  /** Whose copy it is, said beside it where Settings shows another
   * machine's: "on this Mac". */
  where?: string
  /** What is wrong in the file at this key. */
  problems: readonly Problem[]
  /** The section's own control, instead of the schema's. */
  Custom?: CustomRow
  /** In a narrow card, as a widget's (#3926): its control stands under its
   * name but a switch, and what it does is said under the pointer. */
  plain?: boolean
  /** Why the Person may not change it, as its engine says (`useMay`):
   * said after `about`, and how it stands in place of its control. */
  refused?: string
}) {
  // What was wrong when it was refused.
  const { refused, write, forget } = useWrite({ against: setting?.value })
  const set = (value: string) => write(writer.set(row.file, row.key, value))
  const reset = () => write(writer.reset(row.file, row.key))
  const stacked = plain && row.control.kind !== "switch"
  const control = still ? (
    <Stood row={row} value={setting?.value} />
  ) : (
    <Control
      row={row}
      value={setting?.value}
      onSet={set}
      onReset={reset}
      here={here}
    />
  )
  return (
    <RowFrame
      dataKey={row.key}
      title={plain ? <span title={row.about}>{row.title}</span> : row.title}
      about={plain ? undefined : withRefused(row.about, still) || undefined}
      file={row.file}
      where={where}
      from={setting?.from}
      onReset={still ? undefined : reset}
      wrong={[...problems.map((p) => p.message), ...refused]}
      wide={row.control.kind === "lines" || stacked}
    >
      {Custom && !still ? (
        <Custom
          row={row}
          setting={setting}
          set={set}
          reset={reset}
          control={control}
          refused={refused}
          forget={forget}
        />
      ) : stacked ? (
        <div className="flex">{control}</div>
      ) : (
        control
      )}
    </RowFrame>
  )
}

/** How a key the Person may not change stands, in words, where its
 * control would be: an option as `Choice` words it. */
function Stood({ row, value }: { row: Row; value?: JsonValue }) {
  const control = row.control
  if (control.kind === "switch") return <Stands on={value === true} />
  if (control.kind === "file")
    return (
      <span className="text-meta text-muted-foreground">In {row.file}</span>
    )
  const options = "options" in control ? control.options : []
  const worded = (one: JsonValue) => {
    const option = options.find((each) => each.value === one)
    return option ? wordsOf(option) : String(one)
  }
  const shown =
    value === undefined
      ? "Auto"
      : Array.isArray(value)
        ? value.map(worded).join(", ")
        : typeof value === "object" && value !== null
          ? JSON.stringify(value)
          : worded(value)
  return (
    <span className="shrink-0 truncate text-meta text-muted-foreground">
      {shown}
    </span>
  )
}

function Control({
  row,
  value,
  onSet,
  onReset,
  here,
}: {
  row: Row
  value?: JsonValue
  onSet: (value: string) => void
  /** Takes the Person's line out. */
  onReset: () => void
  /** Its file is this computer's, to open here. */
  here: boolean
}) {
  const control = row.control
  switch (control.kind) {
    case "switch":
      return (
        <Switch
          label={row.title}
          on={value === true}
          onChange={(on) => onSet(tomlOf(on))}
        />
      )
    case "choice":
      return (
        <Choice
          label={row.title}
          options={control.options}
          value={value}
          onPick={(picked) => onSet(tomlOf(picked))}
        />
      )
    case "many":
      return (
        <Many
          options={control.options}
          value={Array.isArray(value) ? value : []}
          onChange={(next) => onSet(tomlOf(next))}
        />
      )
    case "number":
      if (control.min !== undefined && control.max !== undefined)
        return (
          <Range
            // The file's new value starts it afresh.
            key={String(value)}
            label={row.title}
            value={value}
            min={control.min}
            max={control.max}
            step={
              control.step ??
              (control.integer ? 1 : (control.max - control.min) / 100)
            }
            onCommit={onSet}
          />
        )
      return (
        <Field
          label={row.title}
          type="number"
          value={value}
          min={control.min}
          max={control.max}
          step={control.integer ? 1 : "any"}
          placeholder="Auto"
          onCommit={onSet}
        />
      )
    case "text":
    case "free":
      return (
        <Field
          label={row.title}
          value={value}
          // Empty, the key is Banda's own: the look's font, the first
          // editor found.
          placeholder="Auto"
          // Words are a string; a value of more than one type, as typed.
          onCommit={(text) =>
            onSet(control.kind === "text" ? tomlOf(text) : text)
          }
        />
      )
    case "lines": {
      const shown = typeof value === "string" ? value : ""
      return (
        <Lines
          // A new value from the file starts the field afresh.
          key={shown}
          label={row.title}
          shown={shown}
          most={control.most}
          // Empty is none: the Person's line goes.
          onCommit={(text) => (text.trim() ? onSet(tomlOf(text)) : onReset())}
        />
      )
    }
    case "file":
      // Another machine's file is edited there, and so is one a device
      // with no file manager shows.
      if (!here || !device.has("open_outside"))
        return (
          <span className="text-meta text-muted-foreground">
            In {row.file}
            {!here && " there"}
          </span>
        )
      return (
        <Button
          variant="outline"
          size="sm"
          onClick={() => device.settings.reveal(row.file)}
        >
          <FileCogIcon />
          Edit in {row.file}
        </Button>
      )
  }
}

/** A number between two: a slider, and its field beside it. The slider
 * writes when it is let go, so a drag is one change to the file, and
 * holds where it was let go till the file says it back. */
function Range({
  label,
  value,
  min,
  max,
  step,
  onCommit,
}: {
  label: string
  value?: JsonValue
  min: number
  max: number
  step: number
  onCommit: (text: string) => void
}) {
  const [dragged, setDragged] = useState<number>()
  // Left out, the file's key is the program's own: the field says Auto,
  // and the slider has no thumb at a number it does not have.
  const unset = typeof value !== "number" && dragged === undefined
  const now = typeof value === "number" ? value : (min + max) / 2
  // As many places as the step has: 0.6, not 0.6000000000000001.
  const places = Math.max(0, -Math.floor(Math.log10(step)))
  const round = (n: number) => Number(n.toFixed(places))
  return (
    <div className="flex items-center gap-3">
      <Slider
        aria-label={label}
        className={cn(
          "w-36",
          unset &&
            "not-focus-within:**:data-[slot=slider-indicator]:opacity-0 not-focus-within:**:data-[slot=slider-thumb]:opacity-0"
        )}
        min={min}
        max={max}
        step={step}
        value={dragged ?? now}
        onChange={(n) => setDragged(round(n))}
        onValueCommitted={(n) => {
          const next = round(Number(n))
          if (next !== value) onCommit(String(next))
        }}
      />
      <Field
        label={label}
        type="number"
        className="w-20"
        placeholder="Auto"
        value={dragged ?? value}
        min={min}
        max={max}
        step={step < 1 ? "any" : 1}
        onCommit={onCommit}
      />
    </div>
  )
}

/** A field that writes on Enter, or when it loses the focus. */
export function Field({
  label,
  value,
  onCommit,
  className,
  ...input
}: {
  label: string
  value?: JsonValue
  onCommit: (text: string) => void
  /** Its width, where it holds more than a word: a list. */
  className?: string
  type?: string
  min?: number
  max?: number
  step?: number | string
  placeholder?: string
}) {
  const shown = value === undefined || value === null ? "" : String(value)
  const commit = (text: string) => {
    if (text !== shown && text !== "") onCommit(text)
  }
  return (
    <Input
      // A new value from the file starts the field afresh.
      key={shown}
      aria-label={label}
      defaultValue={shown}
      className={cn(
        "h-8 text-right font-mono text-meta",
        input.type === "number" ? "w-24" : "w-36",
        className
      )}
      onBlur={(event) => commit(event.currentTarget.value)}
      onKeyDown={(event) => {
        if (event.key === "Enter") commit(event.currentTarget.value)
      }}
      {...input}
    />
  )
}

/** A text of lines, in Markdown, as a Person's words to their Agents: a
 * field the row's width, written as the Person leaves it or the field
 * goes, and how many characters it holds of the `most` it may. Text over
 * it is not written, and says so. */
export function Lines({
  label,
  shown,
  most,
  placeholder,
  onCommit,
  under,
}: {
  label: string
  shown: string
  most?: number
  placeholder?: string
  onCommit: (text: string) => void
  /** What stands under the field, of the text in it now; `over`, it is too
   * long to write. */
  under?: (text: string, over: boolean) => ReactNode
}) {
  const [text, setText] = useState(shown)
  // Counted as the engine counts them: with no blank ends.
  const count = [...text.trim()].length
  const over = most !== undefined && count > most
  // Written once as the field is left or goes: Settings closed, or another
  // section, may take it with no blur. What it wrote last, so the field
  // going after it writes it not again.
  const written = useRef(shown)
  const commit = useRef(() => {})
  useEffect(() => {
    commit.current = () => {
      if (text === written.current || over) return
      written.current = text
      onCommit(text)
    }
  })
  useEffect(() => () => commit.current(), [])
  return (
    <div className="flex flex-col gap-1.5 pt-1">
      <Textarea
        aria-label={label}
        aria-invalid={over || undefined}
        value={text}
        placeholder={placeholder}
        className="max-h-96 min-h-24 font-mono text-meta"
        onChange={(event) => setText(event.currentTarget.value)}
        onBlur={() => commit.current()}
      />
      <div className="flex justify-between gap-3 text-meta text-muted-foreground">
        <span className={cn(over && "text-destructive")}>
          {over
            ? "Too long to write: shorten it to write it"
            : "Written as you leave it"}
        </span>
        {most !== undefined && (
          <span className={cn("tabular-nums", over && "text-destructive")}>
            {count.toLocaleString("en")} / {most.toLocaleString("en")}
          </span>
        )}
      </div>
      {under?.(text, over)}
    </div>
  )
}
