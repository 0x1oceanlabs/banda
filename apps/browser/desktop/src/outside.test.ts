import { EventEmitter } from "node:events"
import type { WebContents } from "electron"
import { expect, test } from "vitest"
import type { BrowserNews } from "@banda/browser-pane/desktop"
import { follow, Way } from "./outside"

const SIGN_IN =
  "https://accounts.google.com/v3/signin/identifier?continue=https%3A%2F%2Fplay.google.com%2Fconsole&token=1"
const REFUSED = "https://accounts.google.com/v3/signin/rejected?rrk=46"

/** A load of `asked`, the Person's or `by` the page, which the site sends
 * on to `shown`, at the place `at` in the tab's history. */
const loads = (
  way: Way,
  at: number,
  asked: string,
  shown = asked,
  by: "page" | "person" = "person"
) => {
  way.starts(asked, by)
  way.shows(shown, at)
}
/** A link or a form of the page's. */
const follows = (way: Way, at: number, asked: string, shown = asked) =>
  loads(way, at, asked, shown, "page")

test("a page opens outside at its own address, and none that is not on the web does", () => {
  const way = new Way()
  expect(way.address).toBeUndefined()
  loads(way, 0, "http://a.com/", "https://a.com/home")
  expect(way.address).toBe("https://a.com/home")
  way.shows("https://a.com/home#two", 1, true)
  expect(way.address).toBe("https://a.com/home#two")
  for (const url of ["about:blank", "file:///home/person/a.html"]) {
    loads(way, 2, url)
    expect(way.address, url).toBeUndefined()
  }
})

test("at Google's sign-in it is where the Person was going, through each step and the refusal", () => {
  const way = new Way()
  loads(way, 0, "https://mail.example.com/")
  loads(way, 1, "https://play.google.com/console", SIGN_IN)
  expect(way.address).toBe("https://play.google.com/console")
  expect(way.refused).toBe(false)
  way.shows("https://accounts.google.com/v3/signin/challenge/pwd", 2, true)
  follows(way, 3, REFUSED)
  expect(way.address).toBe("https://play.google.com/console")
  expect(way.refused).toBe(true)
  // Loaded again, it is the same.
  loads(way, 3, REFUSED)
  expect(way.address).toBe("https://play.google.com/console")
  // It may say so with no load of its own, and leaves it again.
  way.shows(SIGN_IN, 4, true)
  expect(way.refused).toBe(false)
  for (const page of ["rejected", "deniedsigninrejected"]) {
    way.shows(`https://accounts.google.com/signin/v2/${page}`, 5, true)
    expect(way.refused, page).toBe(true)
  }
  loads(way, 6, "https://example.com/")
  expect([way.address, way.refused]).toEqual(["https://example.com/", false])
})

test("a site's own page that begins the sign-in opens, not the address its form asked", () => {
  const way = new Way()
  loads(way, 0, "https://shop.com/login")
  // One that showed nothing, as a download, says nothing.
  way.starts("https://files.com/invoice.pdf", "page")
  follows(way, 1, "https://shop.com/users/auth/google", REFUSED)
  expect(way.address).toBe("https://shop.com/login")
  // The same with a link right to Google's.
  loads(way, 2, "https://news.com/")
  follows(way, 3, SIGN_IN)
  expect(way.address).toBe("https://news.com/")
})

test("a sign-in shown again is where the Person was going then", () => {
  const way = new Way()
  loads(way, 0, "https://news.com/")
  // Google may send an old sign-in on to a new one: at a reload, at Back,
  // the Person's or the page's own, and at Forward.
  const again: [string, "page" | "person"][] = [
    ["", "person"],
    ["https://support.google.com/help", "person"],
    ["https://support.google.com/help", "page"],
  ]
  for (const [left, by] of again) {
    loads(way, 1, "https://play.google.com/console", SIGN_IN)
    if (left) loads(way, 2, left)
    loads(way, 1, SIGN_IN, REFUSED, by)
    expect(way.address, `${left} ${by}`).toBe("https://play.google.com/console")
    expect(way.refused).toBe(true)
  }
  loads(way, 0, "https://news.com/")
  way.shows("https://news.com/?tab=1", 0, true)
  loads(way, 1, REFUSED, SIGN_IN)
  expect(way.address).toBe("https://play.google.com/console")
  loads(way, 0, "https://docs.google.com/", SIGN_IN)
  // The way forward ends where another page shows.
  loads(way, 1, "https://docs.google.com/", REFUSED)
  loads(way, 0, "https://c.com/")
  follows(way, 1, REFUSED)
  expect(way.address).toBe("https://c.com/")
  // Another in the same place is its own.
  loads(way, 0, "https://docs.google.com/", REFUSED)
  expect(way.address).toBe("https://docs.google.com/")
})

test("where it is not known where the Person was going, nothing opens", () => {
  const opened = new Way()
  loads(opened, 0, REFUSED)
  expect([opened.address, opened.refused]).toEqual([undefined, true])

  // The sign-in's address given over another page.
  const typed = new Way()
  loads(typed, 0, "https://news.com/")
  loads(typed, 1, REFUSED)
  expect(typed.address).toBeUndefined()
})

test("a link to a site that asks for a sign-in at once is where the Person was going", () => {
  for (const to of [
    "https://play.google.com/console",
    "https://tool.corp.com/",
  ]) {
    const way = new Way()
    loads(way, 0, "https://news.com/")
    follows(way, 1, to, REFUSED)
    expect(way.address).toBe(to)
  }
})

test("a site's sign-in at another host is no place to go to, at any step", () => {
  const asked =
    "https://shop.auth0.com/authorize?redirect_uri=https://shop.com/callback"
  const step = "https://shop.auth0.com/u/login?state=2"
  const direct = new Way()
  loads(direct, 0, "https://shop.com/login")
  follows(direct, 1, asked, REFUSED)
  expect(direct.address).toBe("https://shop.com/login")

  const shown = new Way()
  loads(shown, 0, "https://shop.com/login")
  follows(shown, 1, asked, step)
  // Its own page opens as any does.
  expect(shown.address).toBe(step)
  loads(shown, 1, step)
  follows(shown, 2, "https://shop.auth0.com/u/google", REFUSED)
  expect(shown.address).toBe("https://shop.com/login")
})

test("a site's own page that says where on it to go next is a place", () => {
  const way = new Way()
  const login = "https://app.com/login?redirect_uri=https://app.com/home"
  loads(way, 0, "https://news.com/")
  follows(way, 1, login)
  follows(way, 2, "https://app.com/auth/google", SIGN_IN)
  expect(way.address).toBe(login)
  loads(way, 1, login, "https://app.com/home")
  follows(way, 2, "https://app.com/files")
  follows(way, 3, "https://app.com/connect/google", SIGN_IN)
  expect(way.address).toBe("https://app.com/files")
})

test("a request is known by the site it goes back to, by each name of it", () => {
  for (const name of [
    "redirect_uri",
    "redirect_to",
    "redirectUrl",
    "wreply",
    "openid.return_to",
  ]) {
    const way = new Way()
    loads(way, 0, "https://shop.com/login")
    const back = encodeURIComponent("https://shop.com/callback")
    follows(way, 1, `https://auth.com/start?${name}=${back}`)
    follows(way, 2, SIGN_IN)
    expect(way.address, name).toBe("https://shop.com/login")
  }
})

test("a request the page moves to with no load is no place to go to", () => {
  const way = new Way()
  loads(way, 0, "https://shop.com/login")
  way.shows("https://shop.com/authorize?redirect_uri=https://app.com/", 1, true)
  follows(way, 2, SIGN_IN)
  expect(way.address).toBe("https://shop.com/login")
})

test("back from a company's own sign-in it is still where the Person was going", () => {
  const idp = "https://idp.corp.com/saml?SAMLRequest=1"
  for (const back of [
    "https://accounts.google.com/samlrp/acs?rpid=1",
    "https://accounts.google.com/oidc/callback?code=1",
    "https://www.google.com/a/corp.com/acs",
  ]) {
    const way = new Way()
    loads(way, 0, "https://play.google.com/console", SIGN_IN)
    follows(way, 1, idp)
    loads(way, 1, idp)
    follows(way, 2, "https://idp.corp.com/code")
    follows(way, 3, back, REFUSED)
    expect(way.address, back).toBe("https://play.google.com/console")
  }
})

test("a page a sign-in led to is a place of its own", () => {
  const way = new Way()
  loads(way, 0, "https://shop.com/login")
  follows(way, 1, SIGN_IN)
  follows(way, 2, "https://shop.com/callback?code=1", "https://app.shop.com/")
  follows(way, 3, SIGN_IN)
  expect(way.address).toBe("https://app.shop.com/")
})

test("a tab's Pane is told as Google refuses, and once it does no more", () => {
  let at = 0
  const page = Object.assign(new EventEmitter(), {
    id: 7,
    navigationHistory: { getActiveIndex: () => at },
  })
  const told: BrowserNews[] = []
  const way = follow(page as unknown as WebContents, (news) => told.push(news))
  const starts = (url: string, initiator?: object, isMainFrame = true) =>
    page.emit("did-start-navigation", { url, isMainFrame, initiator })
  starts("https://shop.com/login")
  page.emit("did-navigate", {}, "https://shop.com/login")
  // A frame in the page is not the page, and a stopped load leaves it.
  starts("https://ads.com/", {}, false)
  page.emit("did-fail-load", {}, -3, "", "https://shop.com/a.zip", true)
  expect(way.address).toBe("https://shop.com/login")
  at = 1
  starts("https://shop.com/google", {})
  page.emit("did-navigate", {}, REFUSED)
  page.emit("did-navigate-in-page", {}, `${REFUSED}#a`, true)
  at = 2
  starts("http://127.0.0.1:1/")
  page.emit("did-fail-load", {}, -312, "", "http://127.0.0.1:1/", true)
  expect(told).toEqual([
    { kind: "refused", from: 7, to: "https://shop.com/login" },
    { kind: "refused", from: 7, to: null },
  ])
})
