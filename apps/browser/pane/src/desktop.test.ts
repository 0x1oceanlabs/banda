import { expect, test } from "vitest"
import { opens } from "./desktop"

test("a page of the browser loads the web, a blank page and the Person's files, and nothing else", () => {
  for (const url of [
    "https://a.test/",
    "http://127.0.0.1:8080/",
    "about:blank",
    "file:///etc/hostname",
  ])
    expect(opens(url), url).toBe(true)
  for (const url of [
    "chrome://settings",
    "javascript:alert(1)",
    "data:text/html,hi",
    "",
  ])
    expect(opens(url), url).toBe(false)
})
