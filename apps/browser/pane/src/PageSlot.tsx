/**
 * A page of the Person's in the slot its Pane draws, a tab's
 * (`PersonPage.tsx`) or an App's site (`SitePane.tsx`): the page, kept in
 * the window's layer, shows over the slot (`pages.ts`), and what it asks
 * shows over the page.
 */
import { type RefObject, useEffect, useRef } from "react"
import { DrawnIn } from "@banda/ui/components/top-layer"
import { browserHost } from "./host"
import { PageDialog } from "./PageDialog"
import type { Page } from "./pages"

/** The slot `page` shows over while it is drawn, darkened while `dimmed`. */
export function usePageSlot(
  page: Page | null,
  dimmed: boolean
): RefObject<HTMLDivElement | null> {
  const slot = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const element = slot.current
    if (!page || !element) return
    page.show(element, dimmed)
    return () => page.release(element)
  }, [page, dimmed])
  return slot
}

/** What `page` asks now, answered through main; the page takes the focus
 * back once it asks no more. */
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
        initialText={page.dialogDraft}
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
