/** A page's dialog, centered in its own view (ADR 0060): of the Person's
 * own tab, or of a machine's (#3502). Only that view is blocked: the
 * Person can still move to another Pane or tab. */
import { type ReactNode, useEffect, useId, useRef, useState } from "react"
import type { Dialog } from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import { Input } from "@banda/ui/components/input"
import { toast } from "@banda/ui/components/sonner"
import { DrawnIn } from "@banda/ui/components/top-layer"
import { GlobeIcon } from "lucide-react"
import { siteOf } from "./desktop"
import { browserHost } from "./host"
import type { Page } from "./pages"

/** What `page` asks now, drawn over it, and answered through main; its
 * page takes the focus back once it asks no more. Nothing while it asks
 * nothing. */
export function PageDialogOver({
  page,
  focused,
}: {
  page: Page
  focused: boolean
}) {
  const { dialog } = page.state
  const { contents } = page
  if (!dialog || contents === null) return null
  return (
    <DrawnIn element={page.over}>
      <PageDialog
        key={dialog.id}
        dialog={dialog}
        focused={focused}
        initialText={page.dialogDraft ?? dialog.default_prompt}
        onText={(text) => page.draftDialog(text)}
        onAnswer={(accept, text) =>
          browserHost()!.dialog(contents, dialog.id, accept, text)
        }
        onDone={() => {
          if (!page.state.dialog) page.focus()
        }}
      />
    </DrawnIn>
  )
}

/** What a card over a page does as it answers: one answer at a time,
 * `onDone` once it went, and a refusal in its words, in a toast where the
 * card went meanwhile. */
export function useAnswering(onDone: () => void) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const gone = useRef(false)
  useEffect(() => {
    gone.current = false
    return () => void (gone.current = true)
  }, [])
  const run = async (answer: () => Promise<void>) => {
    if (busy) return
    setBusy(true)
    setError("")
    try {
      await answer()
      onDone()
    } catch (error) {
      const words = error instanceof Error ? error.message : String(error)
      if (gone.current) return void toast.warning(words)
      setError(words)
      setBusy(false)
    }
  }
  return { busy, error, setError, run }
}

/** A card over the whole of a page's view, apart from the page: what
 * the page asks, by `site`, its `body`, the refusal `error` and its
 * `actions`. Escape is `onEscape`, and Enter `onSubmit`. */
export function OverPage({
  site,
  focused,
  error,
  onEscape,
  onSubmit,
  describedBy,
  children,
  actions,
}: {
  site: string
  focused: boolean
  error: string
  onEscape: () => void
  onSubmit?: () => void
  describedBy?: string
  children: ReactNode
  actions: ReactNode
}) {
  const title = useId()
  const form = useRef<HTMLFormElement>(null)
  useEffect(() => {
    if (focused)
      form.current?.querySelector<HTMLElement>("input, button")?.focus()
  }, [focused])
  return (
    <div
      className="pointer-events-auto absolute inset-0 z-raised flex items-center justify-center bg-background/40 p-3"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault()
          event.stopPropagation()
          onEscape()
        }
      }}
    >
      <form
        ref={form}
        role="dialog"
        aria-modal={false}
        aria-labelledby={title}
        aria-describedby={describedBy}
        className="grid max-h-full w-full max-w-sm gap-4 overflow-y-auto rounded-card border bg-popover p-5 text-ui text-popover-foreground shadow-float"
        onSubmit={(event) => {
          event.preventDefault()
          onSubmit?.()
        }}
      >
        <div
          id={title}
          className="flex items-center gap-2 text-meta text-muted-foreground"
        >
          <GlobeIcon className="size-3.5 shrink-0" />
          {site}
        </div>
        {children}
        {error && (
          <p role="alert" className="text-meta break-words text-destructive">
            {error}
          </p>
        )}
        <div className="flex flex-wrap justify-end gap-2">{actions}</div>
      </form>
    </div>
  )
}

/** `dialog` and its answers, drawn over the whole of its view: what
 * the Person types in a prompt starts as `initialText`, the prompt's own
 * by default, and each change is told `onText`. */
export function PageDialog({
  dialog,
  focused,
  onAnswer,
  onDone,
  initialText = dialog.default_prompt,
  onText,
}: {
  dialog: Dialog
  focused: boolean
  onAnswer: (accept: boolean, text?: string) => Promise<void>
  onDone: () => void
  initialText?: string
  onText?: (text: string) => void
}) {
  const message = useId()
  const [text, setText] = useState(initialText)
  const { busy, error, run } = useAnswering(onDone)
  const answer = (accept: boolean) =>
    run(() =>
      onAnswer(accept, accept && dialog.kind === "prompt" ? text : undefined)
    )
  return (
    <OverPage
      site={`${siteOf(dialog.url)} says`}
      focused={focused}
      error={error}
      onEscape={() => void answer(dialog.kind === "alert")}
      onSubmit={() => void answer(true)}
      describedBy={message}
      actions={
        <>
          {dialog.kind !== "alert" && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() => void answer(false)}
            >
              Cancel
            </Button>
          )}
          <Button type="submit" size="sm" disabled={busy}>
            OK
          </Button>
        </>
      }
    >
      <p
        id={message}
        className="max-h-40 overflow-y-auto break-words whitespace-pre-wrap"
      >
        {dialog.message}
      </p>
      {dialog.kind === "prompt" && (
        <Input
          aria-label="Response"
          value={text}
          onChange={(event) => {
            setText(event.target.value)
            onText?.(event.target.value)
          }}
          disabled={busy}
        />
      )}
    </OverPage>
  )
}
