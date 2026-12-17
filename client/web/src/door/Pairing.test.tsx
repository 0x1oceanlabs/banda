// @vitest-environment happy-dom
/**
 * The card a browser asks at a door with: a code lasts as long as its
 * connection, which a phone ends as the Person leaves the page to send
 * the code (#2241).
 */
import type { Asking } from "@banda/contract"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { Pairing } from "./Pairing"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: Root[] = []
let hidden = false

beforeEach(() => {
  hidden = false
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden)
})

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

/** The card of a phone at devbox's door: what it shows, how its latest
 * asking goes, and how often it asked. */
async function card() {
  const asks: { name: string; heard: (asking: Asking) => void }[] = []
  const paired = vi.fn()
  const root = document.createElement("div")
  document.body.append(root)
  roots.push(createRoot(root))
  const pair = ({ name }: { name: string }, heard: (a: Asking) => void) => {
    asks.push({ name, heard })
    return () => {}
  }
  await act(async () =>
    roots
      .at(-1)!
      .render(
        <Pairing
          machine="devbox"
          suggested={{ name: "Safari on iPhone", kind: "phone" }}
          pair={pair}
          onPaired={paired}
        />
      )
  )
  const goes = (asking: Asking) => act(async () => asks.at(-1)!.heard(asking))
  return {
    root,
    asks,
    goes,
    code: (code: string) =>
      goes({ state: "asked", code, until: Date.now() + 300_000, hostKey: "k" }),
    look: (now: "away" | "back") =>
      act(async () => {
        hidden = now === "away"
        document.dispatchEvent(new Event("visibilitychange"))
      }),
  }
}

const NEW = "This is a new code."

test("a code that ended while the page was away is asked anew as it comes back, and the card says so", async () => {
  const { root, asks, goes, code, look } = await card()
  await code("AAAA-1111")
  expect(root.textContent).not.toContain(NEW)
  await look("away")
  await goes({ state: "lost" })
  // Nobody reads a code there: it waits until the page is in sight.
  expect(asks).toHaveLength(1)
  await look("back")
  expect(asks).toHaveLength(2)
  expect(asks[1]!.name).toBe("Safari on iPhone")
  await code("BBBB-2222")
  expect(root.querySelector('[aria-label="Code"]')!.textContent).toBe(
    "BBBB-2222"
  )
  expect(root.textContent).toContain(NEW)
})

test("a phone may hear that the connection ended only once the page is back", async () => {
  const { root, asks, goes, code, look } = await card()
  await code("AAAA-1111")
  await look("away")
  await look("back")
  // Its connection held: the code is good still.
  expect(asks).toHaveLength(1)
  await goes({ state: "lost" })
  expect(asks).toHaveLength(2)
  // The door does not answer: said, and not asked again by itself.
  await goes({ state: "lost" })
  expect(asks).toHaveLength(2)
  expect(root.textContent).toContain("No answer")
})

test("a connection lost in sight says No answer, and a Person who refused is not asked again", async () => {
  const lost = await card()
  await lost.code("AAAA-1111")
  await lost.goes({ state: "lost" })
  expect(lost.asks).toHaveLength(1)
  expect(lost.root.textContent).toContain("No answer")
  const refused = await card()
  await refused.code("AAAA-1111")
  await refused.look("away")
  await refused.goes({
    state: "refused",
    refusal: { code: "forbidden", message: "Not allowed." },
  })
  await refused.look("back")
  expect(refused.asks).toHaveLength(1)
  expect(refused.root.textContent).toContain("Not allowed")
})
