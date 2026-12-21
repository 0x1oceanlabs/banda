/**
 * A Tile's state, as its terminal keeps it (ADR 0088, decision 4): on
 * screen, a terminal draws as it prints; just past the screen's edge, as
 * the column beside a Strip scrolled by the least is, or on a workspace
 * away, it draws nothing; and as it comes back, by keys, by a hand's
 * swipe or with its workspace, it has drawn what it printed meanwhile
 * before the first frame that shows it, so no stale screen is ever seen.
 * One far off screen draws nothing either, which motion.spec gates.
 * That is the old window's Strip; on the new window's card, a terminal
 * behind another tab or in another Task is hidden the same way.
 *
 * It counts with motion-probe.ts: each terminal's draws, on screen and
 * off, when it came on screen, and the text it drew before.
 *
 * A Tile's size, as the resize gate gives it (decision 5): a terminal's
 * screen and a browser's page take each size their Tile is laid out at,
 * and what their Pane takes of it inside, as a footer or the tabs on the
 * left.
 */
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { writeFileSync } from "node:fs"
import { expect, type Locator, type Page, test } from "@playwright/test"
import { install, read, reset, resetTexts } from "./motion-probe"
import {
  atDoor,
  cardTask,
  nextCard,
  openTask,
  sized,
  startWindow,
  textOf,
  type Window,
} from "./window"

let window: Window
let site: Server | undefined

test.afterEach(async () => {
  await window?.close()
  site?.close()
})

/** A shell loop that prints a numbered line into `printed` and on its
 * screen until `stop` is there, then the last number, `stopped-N`. */
const printing = (stop: string, printed: string) =>
  `i=0; while [ ! -e ${stop} ]; do i=$((i+1)); echo "line-$i" | tee -a ${printed}; sleep 0.02; done; echo "stopped-$i" | tee -a ${printed}`

/** The last line printed into `printed`, once it stopped. */
const stopped = async (printed: string) => {
  await expect.poll(() => textOf(printed)).toMatch(/stopped-\d+/)
  return textOf(printed).match(/stopped-\d+/)![0]
}

/** Terminal `n`'s counts since the probe's last reset. */
const counted = async (page: Page, n: number) =>
  (await page.evaluate(read)).terminals[n]

/** Once terminal `n` came on screen: the text it drew before. */
const drewBefore = async (page: Page, n: number) => {
  await expect
    .poll(async () => (await counted(page, n)).came)
    .toBeGreaterThan(0)
  return (await counted(page, n)).before
}

test("a terminal behind another tab or in another Task draws nothing, and has drawn what it printed as it shows again", async () => {
  test.setTimeout(150_000)
  window = await startWindow()
  const { page, dir } = window
  await cardTask(window, "hello")
  // Every Tile is hidden while the window is away: this one is not.
  expect(await page.evaluate(() => document.visibilityState)).toBe("visible")
  const lines = (printed: string) => textOf(printed).split("\n").length
  const tabs = nextCard(page).locator("[data-tabs='0'] [data-carries]")
  /** A terminal in a tab of its own, in front, which prints. */
  const print = async (n: number) => {
    const into = {
      stop: join(dir, `${n}.stop`),
      printed: join(dir, `${n}.printed`),
    }
    window.banda("act", "terminal.new")
    await expect(tabs).toHaveCount(n + 1)
    const screen = page.getByRole("region", { name: "Terminal screen" })
    await expect(screen).toHaveAttribute("data-state", "running")
    await screen.click()
    await page.keyboard.type(printing(into.stop, into.printed))
    await page.keyboard.press("Enter")
    await expect.poll(() => lines(into.printed)).toBeGreaterThan(3)
    return into
  }
  const behind = await print(0)
  const front = await print(1)
  await page.waitForTimeout(500)

  // The one in front draws as it prints; the one behind its tab prints as
  // much and draws nothing.
  await page.evaluate(install)
  await page.evaluate(reset, false)
  const from = [behind, front].map(({ printed }) => lines(printed))
  await page.waitForTimeout(2000)
  for (const [n, { printed }] of [behind, front].entries())
    expect(lines(printed) - from[n]!, `printed ${n}`).toBeGreaterThan(20)
  expect((await counted(page, 1)).draws[0], "drawn in front").toBeGreaterThan(0)
  expect((await counted(page, 0)).draws, "drawn behind").toEqual([0, 0])

  // Its tab picked: it drew what it printed before the frame that shows it.
  writeFileSync(behind.stop, "")
  const saidBehind = await stopped(behind.printed)
  await page.waitForTimeout(300)
  await page.evaluate(resetTexts)
  await tabs.first().click()
  expect(await drewBefore(page, 0), "drawn before it shows").toContain(
    saidBehind
  )

  // Another Task on the card: neither draws, though one prints on. Back,
  // on its tab, it drew all of it before it shows.
  await tabs.last().click()
  await cardTask(window, "another")
  await expect(tabs).toHaveCount(0)
  await page.waitForTimeout(500)
  await page.evaluate(reset, false)
  const awayFrom = lines(front.printed)
  await page.waitForTimeout(2000)
  expect(lines(front.printed) - awayFrom, "printed away").toBeGreaterThan(20)
  for (const n of [0, 1])
    expect((await counted(page, n)).draws, `drawn away ${n}`).toEqual([0, 0])
  writeFileSync(front.stop, "")
  const saidAway = await stopped(front.printed)
  await page.waitForTimeout(300)
  await page.evaluate(resetTexts)
  await openTask(page, "hello")
  expect(await drewBefore(page, 1), "drawn before it shows").toContain(saidAway)
})

/** How far, on screen, each terminal's canvas is from its screen's size,
 * in the screen's pixels, and the browser's page from its slot, in CSS
 * pixels: 0 once each took the size it is laid out at. Off screen, a
 * terminal sizes nothing and the page waits out of sight: neither is
 * counted. */
const off = (page: Page) =>
  page.evaluate(() => {
    const ratio = devicePixelRatio
    const terminals = [
      ...document.querySelectorAll<HTMLElement>(
        '[aria-label="Terminal screen"]'
      ),
    ].flatMap((screen) => {
      const { left, right } = screen.getBoundingClientRect()
      if (right <= 0 || left >= innerWidth) return []
      const canvas = screen.querySelector("canvas")!
      return [
        Math.abs(canvas.width - Math.round(screen.clientWidth * ratio)) +
          Math.abs(canvas.height - Math.round(screen.clientHeight * ratio)),
      ]
    })
    const box = document.querySelector("[data-held-by]")!
    const slot = document.querySelector("[data-holds]")!
    const [a, b] = [box.getBoundingClientRect(), slot.getBoundingClientRect()]
    const away = b.right <= 0 || b.left >= innerWidth
    return {
      terminals,
      // Less than a pixel is none: the page takes its slot's whole pixels.
      page: away
        ? null
        : Math.floor(
            Math.max(
              Math.abs(a.x - b.x),
              Math.abs(a.y - b.y),
              Math.abs(a.width - b.width),
              Math.abs(a.height - b.height)
            )
          ),
    }
  })

/** Whether all `off` counts are 0. */
const fitted = async (page: Page) => {
  const { terminals, page: box } = await off(page)
  return terminals.every((each) => each === 0) && (box ?? 0) === 0
}

test("a terminal and a browser's page take each size their Tile gives them, and what their Pane keeps inside it", async () => {
  test.skip(
    atDoor(),
    "a key goes into a browser's page by the desktop's Electron"
  )
  test.setTimeout(120_000)
  site = createServer((_, response) => {
    response.writeHead(200, { "content-type": "text/html" })
    response.end("<title>Page</title><body style='margin:0'><h1>Page</h1>")
  })
  await new Promise<void>((done) => site!.listen(0, "127.0.0.1", done))
  const address = `http://127.0.0.1:${(site.address() as AddressInfo).port}/`
  window = await startWindow()
  const { page, dir } = window
  await cardTask(window, "hello")
  await sized(window, 1440)
  const card = nextCard(page)
  const beside = async (name: string) => {
    await card.getByRole("button", { name: "Open beside the Agent" }).click()
    await page.getByRole("menuitem", { name, exact: true }).click()
  }
  await beside("Browser")
  const bar = page.getByRole("textbox", { name: "Address" })
  await bar.fill(address)
  await bar.press("Enter")
  const browser = page.getByRole("region", { name: "Page" })
  await expect(browser).toBeVisible()
  await beside("Terminal")
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  /** Takes `from` a quarter down it, off the line between the tiles which
   * meets the Agent's in the middle, `by` so far, and lets go. */
  const carry = async (from: Locator, by: { x: number; y: number }) => {
    const box = (await from.boundingBox())!
    const at = { x: box.x + box.width / 2, y: box.y + box.height / 4 }
    await page.mouse.move(at.x, at.y)
    await page.mouse.down()
    await page.mouse.move(at.x + by.x, at.y + by.y, { steps: 16 })
    await page.mouse.up()
    // What flew has landed.
    await expect(page.locator("[data-carried]")).toHaveCount(0)
  }
  // The terminal's tab carried down: a tile of its own, under the page's.
  await carry(card.locator("[data-tabs='0'] [data-carries]").last(), {
    x: 0,
    y: 650,
  })
  await expect(card.locator("[data-tabs='1'] [data-carries]")).toHaveCount(1)
  await expect.poll(() => off(page)).toEqual({ terminals: [0], page: 0 })

  // A hand drags the Agent's width: in each frame that lays its slot out
  // at a new size, the page has taken it before the frame is drawn,
  // as an observer of the slot made after the window's own sees.
  await page.evaluate(() => {
    const slot = document.querySelector("[data-holds]")!
    const box = document.querySelector("[data-held-by]")!
    const seen: number[] = []
    ;(globalThis as { seen?: number[] }).seen = seen
    new ResizeObserver(() => {
      const [a, b] = [box.getBoundingClientRect(), slot.getBoundingClientRect()]
      seen.push(
        Math.max(
          Math.abs(a.x - b.x),
          Math.abs(a.y - b.y),
          Math.abs(a.width - b.width),
          Math.abs(a.height - b.height)
        )
      )
    }).observe(slot)
  })
  const agent = card.getByRole("separator", { name: "The Agent's width" })
  await carry(agent, { x: -160, y: 0 })
  const seen = await page.evaluate(
    () => (globalThis as { seen?: number[] }).seen!
  )
  expect(seen.length, "the sizes the slot was laid out at").toBeGreaterThan(5)
  // Less than a pixel: the page takes its slot's whole pixels.
  expect(Math.max(...seen), "how far the page was from its slot").toBeLessThan(
    1
  )
  await page.waitForTimeout(700)
  await expect.poll(() => fitted(page)).toBe(true)

  // The line between the two dragged up: each takes its new height.
  await carry(
    card.getByRole("separator", { name: "The upper tile's height" }),
    { x: 0, y: -120 }
  )
  await page.waitForTimeout(700)
  await expect.poll(() => fitted(page)).toBe(true)

  // Over the whole window and back, each in turn.
  for (const one of [browser, page.getByRole("region").filter({ has: screen })])
    for (const door of [/^Over the whole window/, /^Back in the card/]) {
      await one.getByRole("button", { name: door }).click()
      await page.waitForTimeout(700)
      await expect.poll(() => fitted(page)).toBe(true)
    }

  // The tabs in a row of their own, as browser.toml says, take the
  // slot's top inside the Tile, and on the left its left; and back on top.
  const tabs = page.getByRole("tablist", { name: "Tabs" })
  const file = join(dir, "config/browser.toml")
  writeFileSync(file, 'tabs = "row"\n')
  await expect(
    page.locator("header").getByRole("tablist", { name: "Tabs" })
  ).toHaveCount(0)
  await expect.poll(() => fitted(page)).toBe(true)
  writeFileSync(file, 'tabs = "left"\n')
  await expect(tabs).toHaveAttribute("aria-orientation", "vertical")
  await expect.poll(() => fitted(page)).toBe(true)
  writeFileSync(file, 'tabs = "top"\n')
  await expect(tabs).not.toHaveAttribute("aria-orientation", "vertical")
  await expect.poll(() => fitted(page)).toBe(true)

  // The shell ends: the footer that says so takes its room from the
  // screen, which fits to what is left.
  await screen.click()
  const before = await screen.evaluate((element) => element.clientHeight)
  await page.keyboard.type("exit")
  await page.keyboard.press("Enter")
  await expect(
    page
      .locator("section[data-tile]")
      .filter({ has: screen })
      .getByRole("status")
  ).toContainText("The shell ended.")
  expect(await screen.evaluate((element) => element.clientHeight)).toBeLessThan(
    before
  )
  await expect.poll(async () => (await off(page)).terminals).toEqual([0])
})
