// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { GOES, newSlide, pointerSlide, RESTS, STAYS } from "./slide"

beforeEach(() => vi.useFakeTimers())
afterEach(() => {
  vi.useRealTimers()
  document.body.replaceChildren()
})

test("a pointer that passes by the logo pulls nothing out; one that rests there does (row 24)", () => {
  const { slid, pointer } = newSlide()
  pointer("logo")
  vi.advanceTimersByTime(RESTS - 1)
  pointer(undefined)
  vi.advanceTimersByTime(1000)
  expect(slid.get()).toBe("in")
  pointer("logo")
  vi.advanceTimersByTime(RESTS)
  expect(slid.get()).toBe("out")
})

test("the window's edge pulls it out at once, and it goes a moment after the pointer left", () => {
  const { slid, pointer } = newSlide()
  pointer("side")
  expect(slid.get()).toBe("out")
  pointer(undefined)
  vi.advanceTimersByTime(STAYS - 1)
  expect(slid.get()).toBe("out")
  vi.advanceTimersByTime(1)
  expect(slid.get()).toBe("going")
  vi.advanceTimersByTime(GOES)
  expect(slid.get()).toBe("in")
})

test("it stays out as the pointer goes from one to another, comes back while it goes, and goes only once nothing holds it", () => {
  let held = true
  const { slid, pointer } = newSlide(() => held)
  pointer("side")
  pointer(undefined)
  vi.advanceTimersByTime(10 * STAYS)
  expect(slid.get()).toBe("out")
  pointer("logo")
  vi.advanceTimersByTime(1000)
  expect(slid.get()).toBe("out")
  held = false
  pointer(undefined)
  vi.advanceTimersByTime(STAYS)
  expect(slid.get()).toBe("going")
  pointer("side")
  vi.advanceTimersByTime(1000)
  expect(slid.get()).toBe("out")
})

test("the pointer is followed on the page: not a drag, not a finger, not where it was as the sidebar hid; a field or a menu holds it out", () => {
  document.body.innerHTML = `<i data-logo></i><main></main><div data-side-edge></div>
    <div data-slid><input /></div><div role="menu"></div>`
  const on = (selector: string) => document.querySelector(selector)!
  const move = (selector: string, init: PointerEventInit = {}) =>
    on(selector).dispatchEvent(
      new PointerEvent("pointerover", {
        bubbles: true,
        pointerType: "mouse",
        ...init,
      })
    )
  const { slid, follow } = pointerSlide()
  const stop = follow()
  // As it hides under the pointer, at the window's edge.
  move("[data-side-edge]")
  vi.advanceTimersByTime(STAYS)
  expect(slid.get()).toBe("in")
  move("main")
  move("[data-side-edge]", { buttons: 1 })
  move("[data-side-edge]", { pointerType: "touch" })
  expect(slid.get()).toBe("in")
  // Pressed and dragged off the logo, it comes to nothing.
  move("[data-logo]")
  move("main", { buttons: 1 })
  vi.advanceTimersByTime(2 * RESTS)
  expect(slid.get()).toBe("in")
  move("[data-side-edge]")
  expect(slid.get()).toBe("out")

  const stays = () => {
    vi.advanceTimersByTime(4 * STAYS)
    return slid.get()
  }
  document.querySelector("input")!.focus()
  move("main")
  expect(stays()).toBe("out")
  document.querySelector("input")!.blur()
  on("[role=menu]").setAttribute("data-open", "")
  expect(stays()).toBe("out")
  on("[role=menu]").removeAttribute("data-open")
  expect(stays()).toBe("in")
  // One open before it came is another part's, and holds nothing.
  on("[role=menu]").setAttribute("data-open", "")
  move("[data-side-edge]")
  move("main")
  expect(stays()).toBe("in")
  stop()
  move("[data-side-edge]")
  expect(slid.get()).toBe("in")
})
