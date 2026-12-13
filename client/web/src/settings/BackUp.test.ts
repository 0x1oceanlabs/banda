import { expect, test } from "vitest"
import { fileFor } from "./BackUp"

test("a backup goes by default to ~/Backups, named for its Project and day", () => {
  const day = new Date(2026, 11, 3, 18, 30).getTime()
  expect(fileFor("atlas", day)).toBe("~/Backups/atlas-2026-12-03.banda")
  expect(fileFor(" Client: site / v2 ", day)).toBe(
    "~/Backups/Client-site-v2-2026-12-03.banda"
  )
  expect(fileFor("  ", day)).toBe("~/Backups/project-2026-12-03.banda")
})
