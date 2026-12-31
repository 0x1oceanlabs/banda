/**
 * The Banda menu's foot (ADR 0233): at its left Banda's sign, or what was
 * just done here; at its right what Enter does and the way to a row's
 * acts, each with its key and pressed as well.
 */
import { BandaMark } from "@banda/ui/components/banda-mark"
import { KeyCaps } from "@banda/ui/components/kbd"
import type { Key } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { PICK_FOLDER } from "./browse"
import { OPEN } from "./menu"

const ESC: Key = { code: "Escape" }
const TAB: Key = { code: "Tab" }
const UP: Key = { code: "ArrowUp" }
const DOWN: Key = { code: "ArrowDown" }

/** A press that leaves the focus in the field. */
export const keepFocus = (event: React.MouseEvent) => event.preventDefault()

export function Foot({
  did,
  verb,
  choosing,
  onDo,
  form,
  onCancel,
  onActs,
  pick,
}: {
  /** What was just done, while it is said. */
  did?: string
  /** What Enter does, in a word. */
  verb?: string
  /** There are rows and none is chosen: Enter does nothing until one is. */
  choosing: boolean
  onDo?: () => void
  /** The form it sends instead, by its id. */
  form?: string
  /** Stops waiting for a key, while a row waits for one. */
  onCancel?: () => void
  /** Shows the chosen row's acts, or shuts them. */
  onActs?: () => void
  /** The system's folder picker, beside a path field. */
  pick?: { off: boolean; run: () => void }
}) {
  return (
    <div className="flex h-12 shrink-0 items-center gap-2 border-t pr-3 pl-5 text-meta text-muted-foreground">
      <div className="flex min-w-0 flex-1 items-center gap-2">
        {did === undefined ? (
          <BandaMark
            variant="logo"
            state="rest"
            playful={0}
            className="size-4"
          />
        ) : (
          <span
            role="status"
            className="flex min-w-0 items-center gap-2 text-foreground"
          >
            <span className="size-2 shrink-0 rounded-full bg-added" />
            <span className="truncate">{did}</span>
          </span>
        )}
      </div>
      {pick && (
        <FootButton disabled={pick.off} onClick={pick.run}>
          {PICK_FOLDER}
        </FootButton>
      )}
      {onCancel ? (
        <FootButton keyOf={ESC} onClick={onCancel}>
          Cancel
        </FootButton>
      ) : choosing ? (
        <span className="flex shrink-0 items-center gap-2 px-2">
          <span className="flex gap-0.5">
            <KeyCaps keyOf={UP} />
            <KeyCaps keyOf={DOWN} />
          </span>
          Choose
        </span>
      ) : (
        verb && (
          <FootButton main keyOf={OPEN} onClick={onDo} form={form}>
            {verb}
          </FootButton>
        )
      )}
      {!onCancel && onActs && (
        <>
          <span className="h-4 w-px shrink-0 bg-border" />
          <FootButton keyOf={TAB} onClick={onActs}>
            Actions
          </FootButton>
        </>
      )}
    </div>
  )
}

/** One thing the foot offers, with its key. */
function FootButton({
  main,
  keyOf,
  children,
  ...props
}: {
  /** What Enter does. */
  main?: boolean
  keyOf?: Key
  children: string
  disabled?: boolean
  onClick?: () => void
  form?: string
}) {
  return (
    <button
      type={props.form ? "submit" : "button"}
      tabIndex={-1}
      onMouseDown={keepFocus}
      className={cn(
        "flex h-8 shrink-0 items-center gap-2 rounded-small px-2 font-medium enabled:hover:bg-foreground/5 disabled:opacity-50",
        main && "text-foreground"
      )}
      {...props}
    >
      {children}
      {keyOf && <KeyCaps keyOf={keyOf} className="text-muted-foreground" />}
    </button>
  )
}
