import type { Engine } from "@banda/contract"
import type { Aside } from "@banda/contract/workspaces"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { AsideContext } from "./kept"
import { asideWidget } from "./widgets"

function drawn(aside: Aside | null) {
  const { Widget } = asideWidget
  return renderToStaticMarkup(
    <AsideContext value={aside}>
      <Widget engine={{} as Engine} projects={[]} machines={[]} />
    </AsideContext>
  )
}

test("the Bar still offers to restore an arrangement set aside on start", () => {
  expect(drawn(null)).toBe("")
  const pill = drawn({ workspaces: 2, panes: 7 })
  expect(pill).toContain("2 workspaces, 7 Panes")
  expect(pill).toContain("Bring them back")
})
