/**
 * How slow this machine is just now, told apart from how slow Banda is
 * (#5849): a fixed piece of a page's work, on a blank page inside the
 * window with none of Banda's code or styles in it. It makes rows as a
 * page does, reads their height, narrows them and reads it again, and
 * builds and walks a tree of objects. Each time is one task after a rest,
 * as a key's is, so nothing of the window's runs within it.
 */
import type { Page } from "@playwright/test"
import { round } from "./motion-trace"

/**
 * What the work takes on GitHub's usual runner, in ms: the middle of 48
 * tables of 12 runners, 2026-12-31, whose keys took what the ceilings in
 * ms were set by. A change to the work, or a Chromium that does it faster,
 * needs it measured again there.
 */
const REFERENCE = 17.4

/** How many times slower than `REFERENCE` the machine is, from the work's
 * times before and after what is measured. */
export const slowerThanUsual = (before: number, after: number) =>
  round((before + after) / 2 / REFERENCE, 2)

/** The work's middle time, in ms: some 3 seconds. */
export const yardstick = (page: Page): Promise<number> =>
  page.evaluate(async () => {
    const frame = document.createElement("iframe")
    // Over the window and seen by no one: a page out of sight may lay out
    // nothing.
    frame.style.cssText =
      "position:fixed;inset:0;width:800px;height:600px;opacity:0;pointer-events:none;border:0"
    document.body.append(frame)
    const blank = frame.contentDocument!

    const rows = () => {
      const list = blank.createElement("div")
      for (let at = 0; at < 500; at++) {
        const row = blank.createElement("div")
        row.style.display = "flex"
        row.style.gap = "8px"
        for (const words of ["a sign", `row ${at} of the list`, "now"]) {
          const part = blank.createElement("span")
          part.style.padding = "2px"
          part.textContent = words
          row.append(part)
        }
        list.append(row)
      }
      return list
    }
    type Branch = { name: string; under: Branch[] }
    const tree = (at: number, deep: number): Branch => ({
      name: `node ${at}`,
      under: Array.from({ length: deep && 5 }, (_, one) =>
        tree(at * 5 + one, deep - 1)
      ),
    })
    const walked = ({ name, under }: Branch): number =>
      under.reduce((sum, one) => sum + walked(one), name.length)
    const work = () => {
      const list = rows()
      blank.body.append(list)
      const wide = list.offsetHeight
      list.style.width = "120px"
      const narrow = list.offsetHeight
      list.remove()
      return wide + narrow + walked(tree(0, 5))
    }

    // The first ones are the compiler's, as a key's code is warm by then.
    const warm = 8
    const times: number[] = []
    for (let at = 0; at < warm + 9; at++) {
      await new Promise((rested) => setTimeout(rested, 150))
      // What the window still owes a layout is not the work's.
      void document.body.offsetHeight
      const from = performance.now()
      work()
      if (at >= warm) times.push(performance.now() - from)
    }
    frame.remove()
    return times.sort((a, b) => a - b)[times.length >> 1]
  })
