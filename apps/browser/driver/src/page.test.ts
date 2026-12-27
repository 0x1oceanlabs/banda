import type { Page } from "playwright-core"
import { expect, test } from "vitest"
import type { Dialogs } from "./dialogs"
import { shown } from "./page"

const dialogs: Dialogs = {
  current: () => null,
  watch: () => ({ opened: new Promise(() => {}), stop: () => {} }),
}

/** A loaded page that goes on to the next of `urls` each time its title
 * is asked for, before it answers with that page's own. */
const going = (...urls: string[]) => {
  let at = 0
  return {
    url: () => urls[at],
    title: async () => {
      at = Math.min(at + 1, urls.length - 1)
      return `Title of ${urls[at]}`
    },
    waitForLoadState: async () => {},
  } as unknown as Page
}
const told = async (page: Page) => {
  const { url, title } = await shown(7, page, dialogs, () => "")
  return { url, title }
}

test("a tab's title is of the page at the address it says, though the page goes on meanwhile", async () => {
  expect(await told(going("a"))).toEqual({ url: "a", title: "Title of a" })
  expect(await told(going("a", "b"))).toEqual({ url: "b", title: "Title of b" })
  // Nor is one said to load another titled so.
  const leaves = Object.assign(going("a"), {
    title: async () => "Loading https://b.com/?token=1",
  })
  expect(await told(leaves)).toEqual({ url: "a", title: "" })
  // One that keeps going on has no title to tell.
  expect(await told(going("a", "b", "c", "d"))).toEqual({ url: "d", title: "" })
})
