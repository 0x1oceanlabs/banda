import { vi } from "vitest"
vi.mock("electron", () => ({}))
import type { BrowserWindow } from "electron"
import { expect, it } from "vitest"
import { placed } from "./popup"

/** A window with `across` by `down` pixels for its page. */
const windowOf = (across: number, down: number) =>
  ({
    webContents: { getZoomFactor: () => 1 },
    getContentSize: () => [across, down],
  }) as unknown as BrowserWindow

const BUTTON = { x: 280, y: 60, width: 20, height: 20 }

it("an extension's popup is as large as it asks, its right edge on its button's, and no larger than the room in its window", () => {
  const asks = { width: 380, height: 500 }
  expect(
    placed(windowOf(1280, 800), { ...BUTTON, x: 900 }, asks)
  ).toMatchObject({ x: 540, y: 84, width: 380, height: 500 })
  expect(placed(windowOf(320, 240), BUTTON, asks)).toEqual({
    x: 0,
    y: 84,
    width: 320,
    height: 156,
  })
  // With no room under its button, it is still a popup to see.
  expect(placed(windowOf(20, 70), BUTTON, asks)).toMatchObject({
    width: 25,
    height: 25,
  })
})
