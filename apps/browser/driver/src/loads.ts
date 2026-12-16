/**
 * Which addresses of a Chromium's pages did not open, and why (#2023).
 * Chromium shows a page of its own in place of one whose load failed,
 * whoever began it, a call, a link or a script: Playwright calls that
 * page `chrome-error://` and the browser itself still names the address
 * asked for. So what a tab shows is that address with the reason its last
 * load failed, which is kept here, by address.
 */
import type { BrowserContext, Page } from "playwright-core"
import { errorIn, STOPPED } from "./page"

/** Where Playwright says a page is whose load failed. */
export const ERROR_PAGE = "chrome-error://chromewebdata/"

/** The most addresses whose reason is kept: the latest. */
const KEPT = 200

/** Why `page`, which the browser says is at `url`, did not open, by
 * Chromium's name of the error; nothing of one that did. */
export type Why = (page: Page, url: string) => string | undefined

/** Hears the loads of every page of `context` that fail from now on.
 * Only those: asked for all requests, Playwright would send each one. */
export function loads(context: BrowserContext): Why {
  const reasons = new Map<string, string>()
  context.on("requestfailed", (request) => {
    const why = errorIn(request.failure()?.errorText ?? "")
    if (!request.isNavigationRequest() || !why || why === STOPPED) return
    const url = request.url()
    reasons.delete(url)
    reasons.set(url, why)
    const [oldest] = reasons.keys()
    if (reasons.size > KEPT) reasons.delete(oldest!)
  })
  // A request names no fragment.
  return (page, url) =>
    page.url() === ERROR_PAGE ? reasons.get(url.split("#")[0]!) : undefined
}
