/** The rows of a Pane in the sidebar, in the order offered. */
import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, test, vi } from "vitest"
import { PaneMenu } from "./PaneMenu"

vi.mock("@banda/ui/components/dropdown-menu", () => {
  const plain = ({ children }: { children?: ReactNode }) => <>{children}</>
  return {
    DropdownMenuSeparator: () => null,
    DropdownMenuShortcut: plain,
    DropdownMenuItem: ({ children }: { children?: ReactNode }) => (
      <button type="button">{children}</button>
    ),
  }
})

test("it offers only what the card draws: the zoom, its own window, its Item's rows and Close (#2742, walk 3)", () => {
  const later = {
    id: "agents.later",
    title: "Later…",
    icon: () => null,
    args: {},
  }
  const markup = renderToStaticMarkup(
    <PaneMenu
      stand={{ away: false, beside: [], items: [later] }}
      frame={{ run: () => {}, popOut: "window" }}
    />
  )
  const rows = [...markup.matchAll(/<button[^>]*>(.*?)<\/button>/g)].map(
    ([, inside]) => inside.split(/<[^>]*>/).join("")
  )
  expect(rows).toEqual(["Zoom", "In its own window", "Later…", "Close"])
  expect(markup).not.toContain("Width")
  expect(markup).not.toContain("workspace")
})
