import { readFileSync } from "node:fs"
import type { Frame, Page } from "playwright-core"
import { expect, test } from "vitest"
import type { Dialogs } from "./dialogs"
import { hostAt, read, shown, Unopened } from "./page"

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

/** A page at `at` that goes through each of `through` as its tree is
 * read. */
const passing = (at: string, ...through: string[]) => {
  let url = at
  const main = { url: () => url } as Frame
  const heard = new Set<(frame: Frame) => void>()
  return {
    url: () => url,
    mainFrame: () => main,
    frames: () => [],
    on: (_: string, hears: (frame: Frame) => void) => heard.add(hears),
    off: (_: string, hears: (frame: Frame) => void) => heard.delete(hears),
    title: async () => "Title",
    ariaSnapshot: async () => {
      for (url of through) for (const hears of heard) hears(main)
      return "- text: Read"
    },
    consoleMessages: async () => [],
    pageErrors: async () => [],
    clearConsoleMessages: async () => {},
    clearPageErrors: async () => {},
  } as unknown as Page
}

test("a page that was at another host as it was read tells nothing, there and back too", async () => {
  const here = "https://a.com/1"
  const refused = "The page went to another site while it was read."
  await expect(read(passing(here, "https://b.com/", here))).rejects.toThrow(
    refused
  )
  for (const there of [
    "https://b.com/",
    "blob:https://b.com/0b1c",
    "chrome-error://chromewebdata/",
  ])
    await expect(read(passing(here, there))).rejects.toThrow(refused)
  // One read elsewhere as it left the blank page a tab starts on, and back.
  await expect(
    read(passing("about:blank", "https://b.com/", "about:blank"))
  ).rejects.toThrow(refused)
  // One that stays there is read, and so is one that was nowhere yet.
  for (const page of [
    passing(here),
    passing(here, "https://a.com/2", here),
    passing("about:blank", here),
  ])
    expect((await read(page)).tree).toContain("Read")
})

test("an address that did not open says nothing of where the page went instead", () => {
  const said =
    'page.goto: Navigation to "https://a.com/b" is interrupted by another navigation to "https://b.com/cb?token=abc"'
  const { message } = new Unopened(new Error(said))
  expect(message).toBe(
    "The address did not open: the page went to another meanwhile."
  )
})

/** The cases the engine's `site.rs` runs too, which has the sites and
 * their rules. */
const { sites } = JSON.parse(
  readFileSync(new URL("../../cases/sites.json", import.meta.url), "utf8")
) as { sites: { url: string; host: string | null }[] }

test("a page's host is the engine's, and this computer's own pages have none", () => {
  for (const { url, host } of sites) expect(hostAt(url), url).toBe(host ?? "")
})
