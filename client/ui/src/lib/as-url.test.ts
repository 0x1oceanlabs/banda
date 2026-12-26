import { expect, test } from "vitest"
import { asUrl } from "./as-url"

test("an address is read as a URL, and what is none is null", () => {
  expect(asUrl("https://github.com/o/r#top")?.hash).toBe("#top")
  for (const none of ["", "github.com/o/r", "/home/a.ts", "https://"])
    expect(asUrl(none)).toBeNull()
})
