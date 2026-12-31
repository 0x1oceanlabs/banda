// @vitest-environment happy-dom
import type { ProjectSummary } from "@banda/contract"
import type { Named } from "@banda/contract/machines"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import type { Listed } from "@banda/ui/pane"
import { newStores, StoresContext } from "../calls/stores"
import { HeadWhere, type Place, Where, WhereCard } from "./Where"

const summary: ProjectSummary = {
  id: "p1",
  name: "work",
  folder: "/home/ada/code/work",
  pinned: false,
  archived: false,
  sees_others: false,
  sign: { kind: "letters", text: "W", picked: false },
  trusted: true,
  scratch: false,
  missing: false,
}
const devbox: Named = { name: "devbox", icon: "server" }
const place: Place = { project: "p1", summary }

let root: Root
/** A click on the row the signs stand in. */
const pressed = vi.fn()
beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.useFakeTimers()
  const host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  document.body.replaceChildren()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

/** The card of `of`, as the pointer rests on its signs. */
async function card(of: Place, size: 14 | 16 = 16) {
  act(() =>
    root.render(
      <div onClick={pressed}>
        <Where place={of} size={size} project />
      </div>
    )
  )
  await rest(document.querySelector("[data-where]")!)
  return document.querySelector(CARD)
}
const CARD = '[data-slot="hover-card-content"]'

/** The pointer rests on `signs`. */
const rest = (signs: Element) =>
  act(async () => {
    for (const type of ["pointerenter", "mouseenter", "mouseover", "mousemove"])
      signs.dispatchEvent(new MouseEvent(type, { bubbles: true }))
    await vi.advanceTimersByTimeAsync(500)
  })

test("the two signs are of the size asked, as one target with no tooltip of the browser's", () => {
  for (const size of [14, 16] as const) {
    const html = renderToStaticMarkup(
      <Where place={place} size={size} project machine={devbox} />
    )
    expect(html.match(/data-where=""/g)).toHaveLength(1)
    expect(html).toMatch(
      new RegExp(`data-sign="letters" style="width:${size}px;height:${size}px`)
    )
    expect(html).toMatch(new RegExp(`<svg[^>]* width="${size}"`))
    expect(html).not.toContain("title=")
  }
})

test("a machine out of reach is dim and says why to a screen reader; a Project not trusted says so", () => {
  const html = renderToStaticMarkup(
    <Where
      place={{ ...place, summary: { ...summary, trusted: false } }}
      size={16}
      project
      machine={devbox}
      why="devbox is away"
    />
  )
  expect(html).toContain("opacity-55")
  expect(html).toContain('aria-label="devbox · devbox is away"')
  expect(html).toContain('aria-label="work, not trusted"')
  expect(html).not.toContain("title=")
})

test("the card names the Project and its folder, and a Copy, a missing trust and an Arc only where so", async () => {
  // Each text begins with the sign's letter.
  expect((await card(place))?.textContent).toBe("Wwork~/code/work")
  const more = await card({
    ...place,
    summary: { ...summary, trusted: false },
    copy: "reboot-3f2a",
    leader: { name: "Ground", away: true },
  })
  expect(more?.textContent).toBe(
    "WNot trustedwork~/code/work" +
      "In a copy, reboot-3f2a" +
      "Not trusted: its own settings wait" +
      "Ground leads it, away"
  )
  // Read only: nothing in it takes a click, nor does what it stands in.
  expect(more?.querySelector("button, a")).toBeNull()
  act(() => (more as HTMLElement).click())
  expect(pressed).not.toHaveBeenCalled()
})

test("the signs of a list share one card, which says the place of those the pointer rests on", async () => {
  const other = {
    project: "p2",
    summary: { ...summary, id: "p2", name: "play" },
  }
  act(() =>
    root.render(
      <WhereCard edge="aside">
        <Where place={place} size={14} project />
        <Where place={other} size={14} project />
      </WhereCard>
    )
  )
  const signs = document.querySelectorAll("[data-where]")
  signs.forEach((sign, i) => {
    sign.getBoundingClientRect = () => new DOMRect(0, 100 + 50 * i, 14, 14)
  })
  const tops: number[] = []
  for (const [i, name] of ["work", "play"].entries()) {
    await rest(signs[i]!)
    const cards = document.querySelectorAll(CARD)
    expect(cards).toHaveLength(1)
    expect(cards[0]!.textContent).toContain(name)
    const placed = cards[0]!.parentElement!.style
    tops.push(parseFloat(placed.transform.split(",")[1] ?? placed.top))
  }
  // It goes along with them.
  expect(tops[1]! - tops[0]!).toBe(50)
})

test("a head has its Project's sign, an Arc's only in a Copy, which its list says before its Pane does", async () => {
  const listed = (more: Partial<Listed>): Listed =>
    ({ id: "t1", title: "Look", ...more }) as Listed
  const head = async (of: Listed[], pane: Place = place) => {
    const stores = newStores()
    stores.items.set({ p1: of })
    act(() =>
      root.render(
        <StoresContext value={stores}>
          <HeadWhere place={pane} item="t1" />
        </StoresContext>
      )
    )
    const signs = document.querySelector("[data-where]")
    if (!signs) return null
    await rest(signs)
    return document.querySelector(CARD)?.textContent
  }
  const arc = { hears: [] } as unknown as Listed["arc"]
  expect(await head([listed({})])).toBe("Wwork~/code/work")
  // None lists it, as in a window of its own.
  expect(await head([])).toBe("Wwork~/code/work")
  expect(await head([listed({ arc })])).toBeNull()
  expect(await head([listed({ arc, copy: "c1" })])).toContain("In a copy, c1")
  expect(await head([listed({ arc })], { ...place, copy: "c2" })).toContain(
    "In a copy, c2"
  )
})
