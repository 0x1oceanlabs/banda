import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { loadIcons } from "../lib/icons"
import {
  isMachineIcon,
  lucideOf,
  MachineIcon,
  machineIconOf,
  NOT_A_MACHINE,
} from "./machine-icon"

const names = (await loadIcons()).icons.flatMap(([name, , , was]) => [
  name,
  ...was,
])

test("a machine takes any icon of Lucide's but the one whose name is Banda's word for another (#4878)", () => {
  expect(
    names.filter((name) => lucideOf(machineIconOf(name)) !== name)
  ).toEqual([NOT_A_MACHINE])
})

test("the five icons that had a word of Banda's are written by it still, so an older Banda draws them", () => {
  expect(
    ["monitor", "pc-case", "hard-drive", "monitor-cloud", "smartphone"].map(
      machineIconOf
    )
  ).toEqual(["desktop", "tower", "storage", "vm", "phone"])
  expect(machineIconOf("sailboat")).toBe("sailboat")
})

test("an icon Lucide has not, as a newer Banda's, is none this window draws, and draws as a desktop", () => {
  expect(isMachineIcon("sailboat")).toBe(true)
  expect(isMachineIcon("vm")).toBe(true)
  for (const said of ["toaster-9000", "constructor", "", 7, undefined])
    expect(isMachineIcon(said), String(said)).toBe(false)
  // One of the ten draws at once, with the page.
  expect(renderToStaticMarkup(<MachineIcon icon="tower" />)).toContain("<svg")
})
