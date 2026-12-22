// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, onTestFinished, test, vi } from "vitest"
import { useBorderDrag } from "./use-border-drag"

function mount(axis: "width" | "height" = "width") {
  const box = document.createElement("div")
  const root = createRoot(box)
  const move = vi.fn()
  const finish = vi.fn()
  function Border() {
    const start = useBorderDrag()
    return <div onPointerDown={(event) => start(event, axis, move, finish)} />
  }
  act(() => root.render(<Border />))
  onTestFinished(() => act(() => root.unmount()))
  const handle = box.firstElementChild as HTMLElement
  const capture = vi.fn()
  const release = vi.fn()
  Object.assign(handle, {
    setPointerCapture: capture,
    hasPointerCapture: () => true,
    releasePointerCapture: release,
  })
  const pointer = (type: string, x = 0, y = 0, id = 1, button = 0) =>
    handle.dispatchEvent(
      new PointerEvent(type, {
        bubbles: true,
        cancelable: true,
        clientX: x,
        clientY: y,
        pointerId: id,
        button,
      })
    )
  return {
    move,
    finish,
    capture,
    release,
    pointer,
    remove: () => act(() => root.render(null)),
  }
}

const escape = () =>
  window.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Escape",
      cancelable: true,
    })
  )

test("only the hand that took a border may size it and commit, once (#5054)", () => {
  const first = mount("height")
  const other = mount()
  first.pointer("pointerdown", 10, 20, 1, 2)
  expect(first.capture).not.toHaveBeenCalled()
  first.pointer("pointerdown", 10, 20)
  other.pointer("pointerdown", 1, 1, 2)
  expect(other.capture).not.toHaveBeenCalled()
  expect(document.documentElement.dataset.drag).toBe("height")
  first.pointer("pointermove", 40, 22)
  first.pointer("pointermove", 40, 40, 2)
  first.pointer("pointerup", 40, 40, 2)
  expect(first.move).not.toHaveBeenCalled()
  expect(first.finish).not.toHaveBeenCalled()
  first.pointer("pointermove", 40, 24)
  first.pointer("pointermove", 40, 19)
  expect(first.move.mock.calls).toEqual([[4], [-1]])
  first.pointer("pointerup")
  first.pointer("lostpointercapture")
  first.pointer("pointerup")
  expect(first.finish.mock.calls).toEqual([[true]])
  expect(first.release.mock.calls).toEqual([[1]])
  expect(document.documentElement.dataset.drag).toBeUndefined()
  expect(escape()).toBe(true)
})

test.each(["pointercancel", "lostpointercapture", "escape", "remove", "click"])(
  "a %s releases the border without committing (#5054)",
  (why) => {
    const { pointer, move, finish, remove } = mount()
    pointer("pointerdown", 10)
    if (why !== "click") pointer("pointermove", 5)
    if (why === "escape") expect(escape()).toBe(false)
    else if (why === "remove") remove()
    else pointer(why === "click" ? "pointerup" : why)
    pointer("pointermove", 100)
    pointer("pointerup")
    expect(move.mock.calls).toEqual(why === "click" ? [] : [[-5]])
    expect(finish.mock.calls).toEqual([[false]])
    expect(document.documentElement.dataset.drag).toBeUndefined()
    expect(escape()).toBe(true)
  }
)
