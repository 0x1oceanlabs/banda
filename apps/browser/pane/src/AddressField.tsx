/**
 * The browser Pane's address field (`Address`): what its tab shows, and
 * what the Person types to open, for a page of this device's and a
 * machine's tab alike.
 */
import { type KeyboardEvent, useEffect, useRef, useState } from "react"
import { siteOf } from "./address"

/**
 * The address: the site while the Person reads, the whole address while
 * they edit it. Enter opens what they typed; Esc goes back to the page.
 * `whole`, as a machine's tab has it, it is shown whole while read too.
 */
export function Address({
  ref,
  url,
  whole = false,
  onOpen,
  onLeave,
}: {
  ref: React.RefObject<HTMLInputElement | null>
  url: string
  whole?: boolean
  onOpen: (typed: string) => void
  onLeave: () => void
}) {
  const [editing, setEditing] = useState<string | null>(null)
  /** Whether what it holds is the Person's own text, not its page's: that
   * waits for them while they are in another window (#3623). */
  const typed = useRef(false)
  const read = () => {
    typed.current = false
    setEditing(null)
  }
  /** Whether a press gives the address the focus, and no key or change
   * came since: its lift then selects it whole again (#3623). */
  const fresh = useRef(false)
  // Of a focus that went into a tab's page, or moved while another window
  // had it, the window's events tell: the address gets no such blur.
  const edited = editing !== null
  useEffect(() => {
    if (!edited) return
    const look = () => {
      if (document.activeElement !== ref.current) read()
    }
    window.addEventListener("blur", look)
    window.addEventListener("focus", look)
    return () => {
      window.removeEventListener("blur", look)
      window.removeEventListener("focus", look)
    }
  }, [edited, ref])
  const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
    fresh.current = false
    const leaving = event.key === "Escape"
    if (!leaving && !(event.key === "Enter" && editing?.trim())) return
    event.preventDefault()
    if (!leaving) onOpen(editing!)
    read()
    onLeave()
  }
  return (
    <input
      ref={ref}
      aria-label="Address"
      placeholder="Search or type an address"
      spellCheck={false}
      title={whole ? url : undefined}
      value={
        editing ??
        (whole ? url.replace(/^https?:\/\//, "") : url && siteOf(url))
      }
      onFocus={(event) => {
        if (typed.current) return
        // The whole address is written in and selected at once, before a
        // key can come: React then finds it written and leaves it, and
        // the selection with it (#3602).
        const input = event.currentTarget
        input.value = url
        input.select()
        setEditing(url)
      }}
      onMouseDown={(event) => {
        const held = document.activeElement === event.currentTarget
        // The focus moved while they were away, and no blur told.
        if (!held) read()
        fresh.current = !held || (!typed.current && !document.hasFocus())
      }}
      onMouseUp={(event) => {
        // The click that gave the focus put its caret after it: the whole
        // address is selected again, unless the press was dragged over a
        // part of it.
        const input = event.currentTarget
        const caret = input.selectionStart === input.selectionEnd
        if (fresh.current && caret) input.select()
        fresh.current = false
      }}
      onBlur={(event) => {
        fresh.current = false
        // Still the document's active element, the window lost the focus.
        const kept = document.activeElement === event.currentTarget
        if (!typed.current || !kept) read()
      }}
      onChange={(event) => {
        fresh.current = false
        typed.current = true
        setEditing(event.target.value)
      }}
      onKeyDown={onKey}
      className="h-full min-w-0 flex-1 bg-transparent px-2 text-ui text-muted-foreground outline-none group-data-[selected=true]/tile:text-foreground placeholder:text-muted-foreground/70 focus:text-foreground"
    />
  )
}
