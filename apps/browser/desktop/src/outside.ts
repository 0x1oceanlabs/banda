/**
 * Where a tab's page opens outside Banda (#5356): at its own address, or,
 * while it is at Google's sign-in, where the Person was going before it.
 * Google may refuse to sign in to a page inside another app; the address
 * of its sign-in, with all it carries, never goes outside.
 */

import type { WebContents } from "electron"
import { ABORTED, type BrowserNews } from "@banda/browser-pane/desktop"

const SIGN_IN = "accounts.google.com"

/** Google's pages that say it does not sign in to this browser. */
const REFUSED = /\/signin\/(?:.*\/)?(?:deniedsignin)?rejected\/?$/

/** Where a company's own sign-in, which Google's sent the Person to,
 * brings them back to Google's, at `www.google.com`. */
const BACK = /^\/a\/[^/]+\/acs$/

/** What a request to sign in calls the address it goes back to: OAuth's
 * name, Supabase's, Firebase's, WS-Federation's and OpenID's. */
const RETURN = /^(?:redirect_?(?:ur[il]|to)|wreply|openid\.return_to)$/i

/** `url`, where it is an address on the web. */
function webUrl(url: string): URL | undefined {
  const to = URL.parse(url)
  return to && /^https?:$/.test(to.protocol) ? to : undefined
}

const hostOf = (url: string | undefined) => url && webUrl(url)?.host
const sameHost = (a: string | undefined, b: string) =>
  hostOf(a) !== undefined && hostOf(a) === hostOf(b)

const isGoogles = (url: string) => !!hostOf(url)?.endsWith(".google.com")

/** A page of Google's sign-in. */
function isGoogleSignIn(url: string): boolean {
  const to = webUrl(url)
  return (
    to?.host === SIGN_IN || (isGoogles(url) && BACK.test(to?.pathname ?? ""))
  )
}

/** Whether `url` asks another site's sign-in for the site it goes back to,
 * by OAuth or SAML: it is good once, and in one browser. */
function isRequest(url: string): boolean {
  const asks = [...(webUrl(url)?.searchParams ?? [])]
  return asks.some(
    ([name, value]) =>
      name === "SAMLRequest" ||
      (RETURN.test(name) && !!hostOf(value) && !sameHost(value, url))
  )
}

/** A page of a sign-in, Google's or another's: one the Person goes
 * through, and never where they go. */
const isSignIn = (url: string) => isGoogleSignIn(url) || isRequest(url)

/** A page shown, and where the Person goes: itself, or, at a sign-in, the
 * place they go through it to, where that is known. */
type Shown = { url: string; to?: string }
const goesThrough = ({ url, to }: Shown) => to !== url

/** A tab's way, as its page says where it goes. */
export class Way {
  /** What each place in the tab's history showed last. */
  private readonly places: (Shown | undefined)[] = []
  private shown: Shown = { url: "" }
  /** The load that runs: the address asked, before it is sent on. */
  private load: { asked: string; by: "page" | "person" } = {
    asked: "",
    by: "person",
  }

  /** Where the tab's page opens outside: at its own address, or, at
   * Google's sign-in, where the Person goes. */
  get address(): string | undefined {
    const { url, to } = this.shown
    const at = isGoogleSignIn(url) ? to : url
    return at && webUrl(at) ? at : undefined
  }

  /** Google's page of a refusal shows. */
  get refused(): boolean {
    const to = webUrl(this.shown.url)
    return to?.host === SIGN_IN && REFUSED.test(to.pathname)
  }

  /** A load of another page begins, at `url`: `by` the page, as a link or
   * a form in it, or by the Person's address or their Back. */
  starts(url: string, by: "page" | "person"): void {
    this.load = { asked: url, by }
  }

  /** The page shows, or failed to, at `url`, the place `at` in the tab's
   * history: a load's, or, `within` it, the same one at another address. */
  shows(url: string, at: number, within = false): void {
    const to = within ? this.moved(url) : this.loaded(url, at)
    this.shown = { url, to }
    this.places[at] = this.shown
  }

  private moved(url: string): string | undefined {
    const from = this.shown
    return goesThrough(from) || isSignIn(url) ? from.to : url
  }

  private loaded(url: string, at: number): string | undefined {
    const { shown: from, load } = this
    const was = this.places[at]
    // Shown here before: Back, Forward or a reload.
    const again = was?.url === load.asked ? was : undefined
    // Another page here ends the way forward there was.
    if (!again) this.places.splice(at)
    // A step of a sign-in, whose address may not say so: its request was
    // sent on to it, or the step before it led to it.
    const begun = again ? goesThrough(again) : isSignIn(load.asked)
    const step =
      (begun && sameHost(load.asked, url)) ||
      (goesThrough(from) && load.by === "page" && sameHost(from.url, url))
    if (!step && !isSignIn(url)) return url
    return again ? again.to : this.goal()
  }

  /** Where the Person goes with the load that runs, as it ends at a
   * sign-in. */
  private goal(): string | undefined {
    const { url, to } = this.shown
    const { asked, by } = this.load
    if (isSignIn(asked)) return by === "page" ? to : undefined
    if (by === "person" || isGoogles(asked)) return asked
    // A site's page that begins its sign-in opens again, where the address
    // it asked, as a form's, may not.
    return sameHost(url, asked) || sameHost(to, asked) ? to : asked
  }
}

/** Follows where `page` goes, for where it opens outside, and tells its
 * Pane while Google refuses to sign in there. */
export function follow(
  page: WebContents,
  tell: (news: BrowserNews) => void
): Way {
  const way = new Way()
  let told: string | null = null
  const shows = (url: string, within = false) => {
    way.shows(url, page.navigationHistory.getActiveIndex(), within)
    const to = (way.refused && way.address) || null
    if (to === told) return
    told = to
    tell({ kind: "refused", from: page.id, to })
  }
  page.on("did-start-navigation", (load) => {
    if (load.isMainFrame && !load.isSameDocument)
      way.starts(load.url, load.initiator ? "page" : "person")
  })
  page.on("did-navigate", (_event, url) => shows(url))
  page.on("did-navigate-in-page", (_event, url, isMainFrame) => {
    if (isMainFrame) shows(url, true)
  })
  // A page that did not open is no `did-navigate`. A stopped load, or one
  // that became a download, leaves the page as it was.
  page.on("did-fail-load", (_event, code, _why, url, isMainFrame) => {
    if (isMainFrame && code !== ABORTED) shows(url)
  })
  return way
}
