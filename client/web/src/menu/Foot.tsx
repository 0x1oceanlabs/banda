/**
 * The Banda menu's foot (ADR 0233): at its left Banda's sign, or what was
 * just done here; at its right what Enter does and the way to a row's
 * acts, each with its key and pressed as well.
 */
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { KeyCaps } from "@banda/ui/components/kbd"
import type { Key } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { PICK_FOLDER } from "./browse"
import { OPEN } from "./menu"

const ESC: Key = { code: "Escape" }
const TAB: Key = { code: "Tab" }
const UP: Key = { code: "ArrowUp" }
const DOWN: Key = { code: "ArrowDown" }

/** Drawn once: it stays as it is while the menu is typed in. */
const SIGN = (
  <BandaMark variant="logo" state="rest" playful={0} className="size-4" />
)

/** What Enter does: in a word, by running it or sending a form by its id;
 * or nothing until one of the rows is chosen. */
export type Enter =
  | { verb: string; run: () => void; form?: undefined }
  | { verb: string; form: string; run?: undefined }
  | "choose"

/** A press that leaves the focus in the field. */
export const keepFocus = (event: React.MouseEvent) => event.preventDefault()

export function Foot({
  did,
  enter,
  onCancel,
  onActs,
  pick,
}: {
  /** What was just done, while it is said. */
  did?: string
  enter?: Enter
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
          SIGN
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
      ) : enter === "choose" ? (
        <span className="flex shrink-0 items-center gap-2 px-2">
          <span className="flex gap-0.5">
            <KeyCaps keyOf={UP} />
            <KeyCaps keyOf={DOWN} />
          </span>
          Choose
        </span>
      ) : (
        enter && (
          <FootButton
            keyOf={OPEN}
            className="text-foreground"
            onClick={enter.run}
            type={enter.form ? "submit" : "button"}
            form={enter.form}
          >
            {enter.verb}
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

/** One thing the foot offers, with its key. The second of a double click
 * would do what the next step offers. */
function FootButton({
  keyOf,
  className,
  children,
  onClick,
  ...props
}: Omit<React.ComponentProps<typeof Button>, "className"> & {
  keyOf?: Key
  className?: string
}) {
  return (
    <Button
      variant="ghost"
      tabIndex={-1}
      onMouseDown={keepFocus}
      className={cn("px-2 text-meta", className)}
      onClick={(event) => event.detail < 2 && onClick?.(event)}
      {...props}
    >
      {children}
      {keyOf && <KeyCaps keyOf={keyOf} className="text-muted-foreground" />}
    </Button>
  )
}
