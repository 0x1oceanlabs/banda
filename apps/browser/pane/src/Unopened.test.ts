import { expect, test } from "vitest"
import { THIS_DEVICE, unopenedWords, webAddress } from "./Unopened"

test("an address that did not open says why in plain words, and Chromium's own name only where they do not (#2023)", () => {
  const on = (why: string, url: string, machine = "arc") =>
    unopenedWords(why, url, machine)
  expect(on("ERR_CONNECTION_REFUSED", "http://localhost:5173/")).toEqual({
    words: "Nothing answers at localhost:5173 on arc.",
  })
  expect(on("ERR_NAME_NOT_RESOLVED", "https://gihtub.con:8080/a")).toEqual({
    words: "arc finds no site named gihtub.con.",
  })
  expect(
    on("ERR_CERT_AUTHORITY_INVALID", "https://intranet.acme.dev/")
  ).toEqual({
    words: "intranet.acme.dev has a certificate arc does not trust.",
  })
  expect(on("ERR_INTERNET_DISCONNECTED", "https://github.com/a")).toEqual({
    words: "arc has no network.",
  })
  expect(on("ERR_TOO_MANY_REDIRECTS", "https://example.com/report")).toEqual({
    words: "example.com did not open on arc.",
    name: "ERR_TOO_MANY_REDIRECTS",
  })
  // A name is said whole: `www.` may be what is wrong with it.
  expect(on("ERR_NAME_NOT_RESOLVED", "https://www.acme.dev/")).toEqual({
    words: "arc finds no site named www.acme.dev.",
  })
  // The window's own tabs are on no machine with a name.
  expect(
    on("ERR_INTERNET_DISCONNECTED", "https://a.test/", THIS_DEVICE)
  ).toEqual({ words: "This device has no network." })
  expect(on("ERR_CONNECTION_REFUSED", "http://a.test/", THIS_DEVICE)).toEqual({
    words: "Nothing answers at a.test on this device.",
  })
})

test("a machine's tab opens a web page's address alone, by its scheme as the engine reads it (#4718)", () => {
  expect(webAddress("https://a.test/")).toBe(true)
  expect(webAddress("HTTP://a.test/")).toBe(true)
  expect(webAddress("file:///etc/hostname")).toBe(false)
  expect(webAddress("about:blank")).toBe(false)
  expect(webAddress("a.test")).toBe(false)
})
