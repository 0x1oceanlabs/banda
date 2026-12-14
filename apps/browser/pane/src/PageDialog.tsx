/** A page's dialog, centered in its own view (ADR 0060): of the Person's
 * own tab, or of a machine's (#3502). Only that view is blocked: the
 * Person can still move to another Pane or tab. */
import { useEffect, useId, useRef, useState } from "react"
import type { Dialog } from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import { Input } from "@banda/ui/components/input"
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
  const title = useId()
  const message = useId()
  const form = useRef<HTMLFormElement>(null)
  const [text, setText] = useState(initialText)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  useEffect(() => {
    if (focused)
      form.current?.querySelector<HTMLElement>("input, button")?.focus()
  }, [focused])
  const answer = async (accept: boolean) => {
    if (busy) return
    setBusy(true)
    try {
      await onAnswer(
        accept,
        accept && dialog.kind === "prompt" ? text : undefined
      )
      onDone()
    } catch (error) {
      setError(error instanceof Error ? error.message : String(error))
      setBusy(false)
    }
  }
  return (
    <div
      className="pointer-events-auto absolute inset-0 z-10 flex items-center justify-center bg-background/40 p-3"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault()
          event.stopPropagation()
          void answer(dialog.kind === "alert")
        }
      }}
    >
      <form
        ref={form}
        role="dialog"
        aria-modal={false}
        aria-labelledby={title}
        aria-describedby={message}
        className="grid max-h-full w-full max-w-sm gap-4 overflow-y-auto rounded-card border bg-popover p-5 text-ui text-popover-foreground shadow-float"
        onSubmit={(event) => {
          event.preventDefault()
          void answer(true)
        }}
      >
        <div
          id={title}
          className="flex items-center gap-2 text-meta text-muted-foreground"
        >
          <GlobeIcon className="size-3.5 shrink-0" />
          {siteOf(dialog.url)} says
        </div>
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
        {error && (
          <p role="alert" className="text-meta break-words text-destructive">
            {error}
          </p>
        )}
        <div className="flex flex-wrap justify-end gap-2">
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
        </div>
      </form>
    </div>
  )
}
