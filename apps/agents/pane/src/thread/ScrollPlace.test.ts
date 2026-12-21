import { afterEach, expect, test, vi } from "vitest"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import { heldStill, watchHand } from "./ScrollPlace"

class Wheel extends Event {
  readonly deltaY: number

  constructor(type: string, init: WheelEventInit = {}) {
    super(type, init)
    this.deltaY = init.deltaY ?? 0
  }
}

/** A viewport with only what `watchHand` reads of it. */
class View extends EventTarget {
  scrollHeight = 712
  scrollTop = 416
  clientHeight = 296
  parentElement = null
  replies: Element[] = []

  lands() {
    const reply = {} as Element
    this.replies.push(reply)
    return reply
  }
  querySelectorAll() {
    return this.replies
  }
  closest() {
    return this
  }
}

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

function setup() {
  vi.stubGlobal("WheelEvent", Wheel)
  const clock = { now: 1000 }
  vi.spyOn(performance, "now").mockImplementation(() => clock.now)
  const view = new View()
  const hand = { movedAt: -Infinity } as Parameters<typeof watchHand>[1]
  const heard = vi.fn()
  watchHand(view as unknown as HTMLElement, hand, heard)
  return { view, row: view as unknown as Element, hand, heard, clock }
}

test("a reply there as a row opens is not followed, whatever comes after it (#5093)", () => {
  const { view, row, hand, heard, clock } = setup()
  const reply = view.lands()
  expect(heldStill(hand.stopped, reply, 900)).toBe(false)

  stopFollowing(row)
  expect(heldStill(hand.stopped, reply, 900)).toBe(true)
  // The scroller's own measure at the end, before the row grows, ends nothing.
  view.dispatchEvent(new Event("scroll"))
  expect(heldStill(hand.stopped, reply, 900)).toBe(true)
  // A row below it comes and goes: it is still one there was.
  clock.now = 5000
  view.lands()
  view.replies.pop()
  expect(heldStill(hand.stopped, reply, 5000)).toBe(true)
  // It is no scroll up of a hand's.
  expect(hand.movedAt).toBe(-Infinity)
  expect(heard).not.toHaveBeenCalledWith(true)
})

test("a reply that lands after a row opened, or closed again, is followed", () => {
  const { view, row, hand, clock } = setup()
  view.lands()
  stopFollowing(row)
  stopFollowing(row)
  clock.now = 5000
  expect(heldStill(hand.stopped, view.lands(), 5000)).toBe(false)
})

test("a wheel down, or a hand's own sideways, holds nothing", () => {
  const { view, hand } = setup()
  view.lands()
  view.dispatchEvent(new Wheel("wheel", { deltaY: 120 }))
  const sideways = new Wheel("wheel", { deltaY: 0 })
  Object.defineProperty(sideways, "isTrusted", { value: true })
  view.dispatchEvent(sideways)
  expect(hand.stopped).toBeUndefined()
  expect(hand.movedAt).toBe(-Infinity)
})
