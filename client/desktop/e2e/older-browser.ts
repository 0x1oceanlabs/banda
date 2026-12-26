import type { Page } from "@playwright/test"

/** Takes the page's highlights away, as a Safari before 17.2 has none. */
export const withoutHighlights = (page: Page) =>
  page.evaluate(() => {
    Object.defineProperty(CSS, "highlights", { value: undefined })
    Object.defineProperty(globalThis, "Highlight", { value: undefined })
  })
