/**
 * The parts every row of Settings is drawn with (ADR 0016, decision 4),
 * the Window's and an App's section's own alike: rows in a card under a
 * title, the frame of one row, and a choice among a few options.
 */
import { Segment, Segments } from "./segments"
import type { JsonValue } from "@banda/contract"
import type { From, Option } from "@banda/contract/settings"
import {
  type ComponentProps,
  createContext,
  type ReactNode,
  useContext,
} from "react"
import { Undo2Icon } from "lucide-react"
import { cn } from "../lib/utils"
import { Button } from "./button"
import { Card } from "./card"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "./select"

/** The key the link of these settings names, which its row shows lit. */
export const LitKey = createContext<string | undefined>(undefined)

/** What a settings key is set in: a link or the search that names the key
 * brings it into view, lit. A `RowFrame` is one already. */
export function Keyed({
  dataKey,
  around,
  className,
  ...props
}: ComponentProps<"div"> & {
  /** What a link names it by. */
  dataKey: string
  /** What is in it has a ground of its own, as a button or a card, which
   * would hide one of the row's: a line around it says it is lit. */
  around?: boolean
}) {
  return (
    <div
      {...props}
      data-key={dataKey}
      data-lit={useContext(LitKey) === dataKey || undefined}
      className={cn(
        around
          ? "outline-offset-4 outline-primary/60 data-lit:outline-2"
          : "transition-colors data-lit:bg-accent/60",
        className
      )}
    />
  )
}

/** Rows in a card, a line between each. */
export function Rows({ children }: { children: ReactNode }) {
  return <Card className="gap-0 divide-y py-0">{children}</Card>
}

/** A group of rows under its title, if it has one, and beside it whose
 * copy the group is, where that is not as its file says under the rows;
 * at the title's end, what acts on the group as a whole, as Invite. */
export function Group({
  title,
  whose,
  action,
  children,
}: {
  title?: string
  whose?: ReactNode
  action?: ReactNode
  children: ReactNode
}) {
  return (
    <div className="flex flex-col gap-2">
      {title && (
        <div className="flex items-center gap-2 px-3">
          <h2 className="flex flex-1 flex-wrap items-center gap-x-1 text-meta font-medium text-muted-foreground">
            {title}
            {whose && (
              <>
                <span aria-hidden>·</span>
                <span className="font-normal">{whose}</span>
              </>
            )}
          </h2>
          {action}
        </div>
      )}
      <Rows>{children}</Rows>
    </div>
  )
}

/** Whose copy a row is, beside its title, where Settings shows another
 * machine's: "on this Mac". */
export function Whose({ children }: { children: ReactNode }) {
  return (
    <span className="text-meta font-normal text-muted-foreground">
      {children}
    </span>
  )
}

/**
 * The frame of every row, the schema's or a section's own: what it is,
 * where its value comes from, a ↶ for the Person's line, its control, and
 * what is wrong.
 */
export function RowFrame({
  dataKey,
  title,
  about,
  file,
  from,
  where,
  onReset,
  wrong,
  wide,
  under,
  children,
}: {
  /** What a link names it by. */
  dataKey: string
  title: ReactNode
  about?: ReactNode
  /** Its file; none for a row of the engine's, as a Project's name. */
  file?: string
  from?: From
  /** Whose copy it is, where Settings shows another machine's. */
  where?: string
  /** Takes the Person's line out; shown when the value is theirs. */
  onReset?: () => void
  /** What was wrong, a message a line; each once. */
  wrong?: readonly string[]
  /** Its control takes the row's width, under what it is: a text of
   * lines. */
  wide?: boolean
  /** What stands under it all: more to know, or to do. */
  under?: ReactNode
  /** Its control; none for a row that only says something. */
  children?: ReactNode
}) {
  const mine = from?.layer === "file"
  return (
    <Keyed dataKey={dataKey} className="flex flex-col gap-2 px-3 py-3">
      {/* A control with no room beside its words goes under them. */}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <div className="flex min-w-40 flex-1 flex-col gap-0.5">
          <div className="flex flex-wrap items-baseline gap-x-2 text-ui font-medium">
            {title}
            {where && <Whose>{where}</Whose>}
          </div>
          {about && (
            <div className="text-meta text-muted-foreground">{about}</div>
          )}
        </div>
        <div className="ml-auto flex max-w-full items-center gap-2 empty:hidden">
          {mine && onReset && (
            <Button
              variant="ghost"
              size="icon-sm"
              className="text-muted-foreground"
              aria-label={`Reset ${dataKey}`}
              title={`Reset: take your line out of ${lineOf(from, file)}`}
              onClick={onReset}
            >
              <Undo2Icon />
            </Button>
          )}
          {!wide && children}
        </div>
      </div>
      {wide && children}
      {under}
      {[...new Set(wrong ?? [])].map((message) => (
        <p key={message} role="alert" className="text-meta text-destructive">
          {message}
        </p>
      ))}
    </Keyed>
  )
}

/** The Person's line a value comes from, as ↶ says it: `look.toml:125`.
 * The window says no file and no line beside a row (ADR 0149, decision
 * 6). */
function lineOf(from: From | undefined, file: string | undefined): string {
  const said = from?.path?.split(/[\\/]/).pop() ?? file ?? "your file"
  return `${said}${from?.line ? `:${from.line}` : ""}`
}

/** An option as a key and a value of a list: `true` and `"true"` apart. */
function keyOf(value: JsonValue | undefined): string {
  return JSON.stringify(value ?? null)
}

/** An option of a choice, in words of its own instead of its value. */
export type Worded = Option & { words?: string }

/** An option in words: its own, its title, or its value as a Person
 * reads it. */
export function wordsOf(option: Worded): string {
  if (option.words !== undefined) return option.words
  if (option.title !== undefined) return option.title
  if (option.value === true) return "On"
  if (option.value === false) return "Off"
  // The file's word as a Person reads it: `out-of-sight`, Out of sight.
  const word = String(option.value).replaceAll("-", " ")
  return word.charAt(0).toUpperCase() + word.slice(1)
}

/** How many characters a choice's options may say together and still
 * stand side by side: past it, they squeeze the row's title. */
const SIDE_BY_SIDE_MOST = 44

/** A few short options side by side; more, or longer, in a list. */
export function Choice({
  label,
  options,
  value,
  onPick,
}: {
  label: string
  options: Worded[]
  value?: JsonValue
  onPick: (value: JsonValue) => void
}) {
  const sideBySide =
    options.length <= 4 &&
    options.reduce((sum, option) => sum + wordsOf(option).length, 0) <=
      SIDE_BY_SIDE_MOST
  if (sideBySide) {
    return (
      <Segments aria-label={label}>
        {options.map((option) => (
          <Segment
            key={keyOf(option.value)}
            checked={option.value === value}
            title={option.about}
            onClick={() => onPick(option.value)}
          >
            {wordsOf(option)}
          </Segment>
        ))}
      </Segments>
    )
  }
  return (
    <Select
      value={keyOf(value)}
      onValueChange={(picked) => {
        const option = options.find((o) => keyOf(o.value) === picked)
        if (option) onPick(option.value)
      }}
    >
      <SelectTrigger aria-label={label} className="min-w-36">
        <SelectValue>
          {(picked: string) => {
            const option = options.find((o) => keyOf(o.value) === picked)
            return option ? wordsOf(option) : ""
          }}
        </SelectValue>
      </SelectTrigger>
      {/* Under the trigger and ending with it, as wide as its words. */}
      <SelectContent
        align="end"
        alignItemWithTrigger={false}
        className="w-auto min-w-(--anchor-width)"
      >
        {options.map((option) => (
          <SelectItem key={keyOf(option.value)} value={keyOf(option.value)}>
            {wordsOf(option)}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/** Some of the options, in the order they are picked. */
export function Many({
  options,
  value,
  onChange,
}: {
  options: Option[]
  value: JsonValue[]
  onChange: (next: JsonValue[]) => void
}) {
  return (
    <div className="flex flex-wrap justify-end gap-1">
      {options.map((option) => {
        const on = value.includes(option.value)
        return (
          <button
            key={keyOf(option.value)}
            type="button"
            aria-pressed={on}
            title={option.about}
            onClick={() =>
              onChange(
                on
                  ? value.filter((v) => v !== option.value)
                  : [...value, option.value]
              )
            }
            className={cn(
              "flex h-6 items-center rounded-control px-2 text-meta hover:text-foreground",
              // Chosen as a `Segment` is, each on its own.
              on
                ? "bg-background text-foreground inset-ring inset-ring-border"
                : "bg-foreground/6 text-muted-foreground"
            )}
          >
            {wordsOf(option)}
          </button>
        )
      })}
    </div>
  )
}
