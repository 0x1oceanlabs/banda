// @vitest-environment happy-dom
import type { ProjectId } from "@banda/contract"
import { startNaming, stopNaming, useNaming } from "@banda/ui/lib/naming"
import type { Listed } from "@banda/ui/pane"
import { act, StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import { TitleField } from "./Title"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const project = "p" as ProjectId
const listed: Listed = {
  id: "t",
  title: "Notes",
  mark: "idle",
  changed: 0,
  pane: { kind: "agents.task", args: { thread: "t" } },
}

function Row() {
  const naming = useNaming(project, listed.id, "row")
  return (
    naming && <TitleField project={project} listed={listed} naming={naming} />
  )
}

test.each(["Escape", "Enter"])(
  "after F2 in the list, %s returns the keys there even when StrictMode runs the field's layout twice (#5043)",
  async (key) => {
    const list = document.body.appendChild(document.createElement("div"))
    list.tabIndex = 0
    const root = createRoot(list)
    try {
      act(() =>
        root.render(
          <StrictMode>
            <Row />
          </StrictMode>
        )
      )
      list.focus()
      act(() => startNaming(project, listed.id, "row"))
      const input = list.querySelector("input")!
      expect(document.activeElement).toBe(input)
      act(() => {
        input.dispatchEvent(
          new KeyboardEvent("keydown", { key, bubbles: true })
        )
      })
      expect(input.isConnected).toBe(false)
      await vi.waitFor(() => expect(document.activeElement).toBe(list))
    } finally {
      act(() => root.unmount())
      stopNaming()
      list.remove()
    }
  }
)
