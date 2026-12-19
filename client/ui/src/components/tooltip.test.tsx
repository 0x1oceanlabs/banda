// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { Button } from "./button"
import { TIP_REST, Tips } from "./tooltip"

afterEach(() => {
  vi.useRealTimers()
  document.body.replaceChildren()
})

const draw = async (node: React.ReactNode) => {
  const host = document.body.appendChild(document.createElement("div"))
  await act(async () => createRoot(host).render(node))
  return host
}

test("a Button's title is Banda's tip, not the system's, and names it where it shows no words (#4428)", async () => {
  const host = await draw(
    <>
      <Button title="Search (Alt+K)">
        <svg />
      </Button>
      <Button title="Close" aria-label="Close the Pane">
        <svg />
      </Button>
      <Button title="Saves the draft">
        <span>Save</span>
      </Button>
      <Button>Plain</Button>
      <Button title="Later (Z)">
        <Said />
      </Button>
    </>
  )
  const [search, close, save, plain, later] = [
    ...host.querySelectorAll("button"),
  ]
  expect(host.querySelector("[title]")).toBeNull()
  expect(search!.dataset.tip).toBe("Search (Alt+K)")
  expect(search!.getAttribute("aria-label")).toBe("Search (Alt+K)")
  expect(close!.getAttribute("aria-label")).toBe("Close the Pane")
  expect(save!.dataset.tip).toBe("Saves the draft")
  expect(save!.hasAttribute("aria-label")).toBe(false)
  expect(save!.getAttribute("aria-description")).toBe("Saves the draft")
  expect(plain!.hasAttribute("data-tip")).toBe(false)
  // Words a child draws of its own name it too.
  expect(later!.hasAttribute("aria-label")).toBe(false)
})

function Said() {
  return <span>Later</span>
}

test("the one tip shows after the pointer rests, the next along a row at once, and a press takes it away", async () => {
  vi.useFakeTimers()
  const host = await draw(
    <>
      <Button title="Search (Alt+K)">
        <svg />
      </Button>
      <Button title="Close">
        <svg />
      </Button>
      <Tips />
    </>
  )
  const [search, close] = [...host.querySelectorAll("button")]
  // What fades out stays a while, closed.
  const tip = () => document.querySelector('[data-slot="tip"][data-open]')
  const move = (from: Element | null, to: Element) =>
    act(async () => {
      if (from)
        from.dispatchEvent(
          new PointerEvent("pointerout", { bubbles: true, relatedTarget: to })
        )
      to.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }))
    })

  await move(null, search!)
  expect(tip()).toBeNull()
  await act(async () => vi.advanceTimersByTime(TIP_REST))
  expect(tip()?.textContent).toBe("SearchAlt+K")

  await move(search!, close!)
  await act(async () => vi.advanceTimersByTime(0))
  expect(tip()?.textContent).toBe("Close")

  await act(async () => {
    close!.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }))
    vi.advanceTimersByTime(1000)
  })
  expect(tip()).toBeNull()

  // What was pressed stays quiet until the pointer leaves it.
  await move(null, close!)
  await act(async () => vi.advanceTimersByTime(TIP_REST))
  expect(tip()).toBeNull()
  await move(close!, search!)
  await act(async () => vi.advanceTimersByTime(TIP_REST))
  expect(tip()?.textContent).toBe("SearchAlt+K")

  // A tip whose button leaves the page goes with it.
  await act(async () => {
    search!.remove()
    await Promise.resolve()
  })
  expect(tip()).toBeNull()
})
