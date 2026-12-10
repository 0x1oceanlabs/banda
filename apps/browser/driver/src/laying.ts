/**
 * The check of a Visual's page, on the machine (ADR 0132, decision 7;
 * ADR 0037, decision 3): the driver lays the Agent's page out in a
 * Chromium with no profile, as the Thread would show it, and answers its
 * heights, or its height, its picture and what its console said. Each
 * page has a context of its own that keeps nothing, with no permissions, no downloads, no new
 * pages and no way to leave the page; the page is served there as the
 * Thread's frame gets it: dressed, as the engine sends it, and sandboxed
 * by its response.
 */
import type { Appearance, Fit, Previewed } from "@banda/contract/agents"
import type { Look } from "@banda/contract/look"
import {
  fitted,
  Logs,
  lookedAt,
  MEASURE,
  PAINTED,
  SANDBOX,
  TALLEST,
  VIEWPORT,
  type VisualLook,
  visualLookOf,
} from "@banda/contract/visual"
import type { Browser, CDPSession, Page } from "playwright-core"
import { type Fields, fieldsOf, invalid, text } from "./decode"

/** Where a page being laid out is served: no site's address. */
const ADDRESS = "https://visual.invalid/"
/** How long any step of a page has: the engine waits less. */
const STEP = 15_000
/** The widest a page is laid out, and the most widths asked at once: the
 * engine asks nine (`FIT_WIDTHS`). */
const WIDEST = 4_000
const WIDTHS = 16

/** The page loaded, or took its time: a script's expression. */
const LOADED = `document.readyState === "complete" || new Promise((done) => {
  addEventListener("load", done)
  setTimeout(done, 3000)
})`

/** A width a request names. */
function widthOf(value: unknown): number {
  if (typeof value === "number" && Number.isSafeInteger(value))
    if (value >= 1 && value <= WIDEST) return value
  throw invalid('"width" is not a page\'s width.')
}

/** The look a request gives, as `banda look` says it; none when the
 * engine could not read one, and the page then wears its own. */
const lookOf = (from: Fields, dark: boolean): VisualLook =>
  visualLookOf((fieldsOf(from.look) as Look | undefined) ?? null, dark)

/** A hex colour as CDP takes one. */
function colourOf(hex: string | undefined) {
  const parts = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex ?? "")
  if (!parts) return undefined
  const [r, g, b] = parts.slice(1).map((part) => parseInt(part, 16))
  return { r: r!, g: g!, b: b!, a: 1 }
}

/** A page loaded at `width`, in `look`'s colours, with what its console
 * says. */
type Laid = { page: Page; session: CDPSession; logs: Logs }

/** Loads `html` in a context of its own, gives it to `work`, and lets the
 * context go. */
async function inPage<T>(
  browser: Browser,
  html: string,
  width: number,
  look: VisualLook,
  work: (laid: Laid) => Promise<T>
): Promise<T> {
  const context = await browser.newContext({
    viewport: { width, height: VIEWPORT },
    deviceScaleFactor: 1,
    colorScheme: look.theme,
    permissions: [],
    acceptDownloads: false,
  })
  try {
    context.setDefaultTimeout(STEP)
    const page = await context.newPage()
    // No new pages, and no way to leave this one.
    context.on("page", (other) => {
      if (other !== page) void other.close().catch(() => {})
    })
    await context.route("**/*", (route) => {
      const request = route.request()
      if (request.url() === ADDRESS && request.frame() === page.mainFrame())
        return route.fulfill({
          status: 200,
          headers: {
            "Content-Type": "text/html; charset=utf-8",
            // An opaque origin, as the window serves it.
            "Content-Security-Policy": `sandbox ${SANDBOX}`,
            "X-Content-Type-Options": "nosniff",
            "Cache-Control": "no-store",
          },
          body: html,
        })
      // No content: the page stays as it is, where a navigation refused
      // would show Chromium's page for the error.
      if (request.isNavigationRequest() && request.frame() === page.mainFrame())
        return route.fulfill({ status: 204 })
      return route.fallback()
    })
    const logs = new Logs()
    page.on("console", (said) => logs.hear(said.type(), said.text()))
    // What a script threw and nothing caught, in the console's words.
    page.on("pageerror", (thrown) =>
      logs.hear("error", `Uncaught ${thrown.name}: ${thrown.message}`)
    )
    const session = await context.newCDPSession(page)
    // The page has no ground of its own; the picture shows it on the
    // Thread's, as the Thread does.
    const ground = colourOf(look.variables["--background"])
    if (ground)
      await session.send("Emulation.setDefaultBackgroundColorOverride", {
        color: ground,
      })
    // Playwright hears of no load once a page tried to leave, so the
    // page itself says when it loaded.
    await page.goto(lookedAt(ADDRESS, look), { waitUntil: "commit" })
    await page.evaluate(LOADED)
    return await work({ page, session, logs })
  } finally {
    await context.close().catch(() => {})
  }
}

/** The page's height at each of `widths`, in one page resized. */
async function measured({ page }: Laid, widths: readonly number[]) {
  const fits: Fit[] = []
  for (const width of widths) {
    await page.setViewportSize({ width, height: VIEWPORT })
    fits.push({ width, height: await page.evaluate<number>(MEASURE) })
  }
  return fits
}

/** The check: the page's height, console and picture at `width`, the
 * picture no longer than a model reads one. */
async function checked(
  { page, session, logs }: Laid,
  width: number,
  appearance: Appearance
): Promise<Previewed> {
  const height = await page.evaluate<number>(MEASURE)
  const tall = Math.max(1, Math.min(TALLEST, height))
  await page.setViewportSize({ width, height: tall })
  await page.evaluate(PAINTED)
  // By its longer side, so that side is as long as it may be.
  const fit = fitted(width, tall)
  const scale = tall > width ? fit.height / tall : fit.width / width
  const { data } = await session.send("Page.captureScreenshot", {
    format: "png",
    clip: { x: 0, y: 0, width, height: tall, scale },
  })
  return {
    width,
    height,
    console: logs.said(),
    pictures: [{ mime: "image/png", data }],
    // The scheme the look gave: a theme with one has no other.
    appearances: [appearance],
  }
}

/** Two checks of a page as one: a picture each, the taller height, and
 * the second's console lines the first did not say. */
function both(first: Previewed, second: Previewed): Previewed {
  const said = new Set(first.console.map(({ level, text }) => level + text))
  return {
    ...first,
    height: Math.max(first.height, second.height),
    console: [
      ...first.console,
      ...second.console.filter(({ level, text }) => !said.has(level + text)),
    ],
    pictures: [...first.pictures, ...second.pictures],
    appearances: [...first.appearances, ...second.appearances],
  }
}

/** A Visual's heights at several widths, for the frame that shows it:
 * `{ html, widths, look? }`. */
export function measureVisual(
  browser: Browser,
  params: Fields
): Promise<Fit[]> {
  const html = text(params, "html")
  const asked = Array.isArray(params.widths) ? params.widths : []
  if (asked.length < 1 || asked.length > WIDTHS)
    throw invalid('"widths" are the widths to lay the page out at.')
  const widths = asked.map(widthOf)
  const look = lookOf(params, false)
  return inPage(browser, html, widths[0]!, look, (laid) =>
    measured(laid, widths)
  )
}

/** The check before a Visual shows: `{ html, width, appearance?,
 * look? }`. With no appearance, it is laid out in dark and in light,
 * where the look has both. */
export async function checkVisual(
  browser: Browser,
  params: Fields
): Promise<Previewed> {
  const html = text(params, "html")
  const width = widthOf(params.width)
  const check = (look: VisualLook) =>
    inPage(browser, html, width, look, (laid) =>
      checked(laid, width, look.theme)
    )
  if (params.appearance === "dark" || params.appearance === "light")
    return check(lookOf(params, params.appearance === "dark"))
  const [dark, light] = [lookOf(params, true), lookOf(params, false)]
  if (dark.theme === light.theme) return check(dark)
  const [first, second] = await Promise.all([check(dark), check(light)])
  return both(first, second)
}
