import { describe, expect, it } from "vitest"
import { DEFAULT_BAR } from "@banda/contract/look"
import { type Known, placed } from "./placed"

/** The Bar's own widgets that stand last on the right when no part lists
 * them. */
const OWN = ["window.update", "window.problems", "window.connection"]

const known =
  (theirs: Record<string, Known>) =>
  (id: string): Known =>
    theirs[id]

describe("the bar's widgets", () => {
  it("stand in each part in the look's order, each once", () => {
    const { parts, problems } = placed(
      {
        ...DEFAULT_BAR,
        center: ["sidebar.counts"],
        right: ["git.branch", "harnesses.limits", "git.branch"],
      },
      known({
        "sidebar.counts": "shown",
        "git.branch": "shown",
        "harnesses.limits": "shown",
      })
    )
    expect(parts).toEqual({
      left: [],
      center: ["sidebar.counts"],
      right: ["git.branch", "harnesses.limits", ...OWN],
    })
    expect(problems).toEqual([])
  })

  it("leave out one whose module does not run, saying nothing", () => {
    const { parts, problems } = placed(
      {
        ...DEFAULT_BAR,
        center: [],
        right: ["harnesses.limits", "workspaces.aside"],
      },
      known({
        "harnesses.limits": "off",
        "workspaces.aside": "shown",
      })
    )
    expect(parts.right).toEqual(["workspaces.aside", ...OWN])
    expect(problems).toEqual([])
  })

  it("ignore the two retired widgets in a saved bar without reporting a problem", () => {
    const { parts, problems } = placed(
      { ...DEFAULT_BAR, center: [], right: [] },
      known({})
    )
    expect(parts.left).toEqual([])
    expect(parts.right).toEqual(OWN)
    expect(problems).toEqual([])
  })

  it("name an id no module has at its line, as keys.toml's are", () => {
    const { parts, problems } = placed(
      { ...DEFAULT_BAR, center: [], right: ["git.brnch"] },
      known({}),
      {
        "bar.right": {
          value: ["git.brnch"],
          from: {
            layer: "file",
            path: "/home/me/.config/banda/look.toml",
            line: 3,
          },
        },
      }
    )
    expect(parts.right).toEqual(OWN)
    expect(problems).toEqual([
      {
        path: "/home/me/.config/banda/look.toml",
        line: 3,
        key: "bar.right",
        message: 'bar.right names "git.brnch", and no module has that widget',
      },
    ])
  })

  it("ignores both retired widgets in any part while preserving other positions", () => {
    const saved = {
      ...DEFAULT_BAR,
      left: [],
      center: ["workspaces.list", "harnesses.limits", "window.flow"],
      right: [],
    }
    const { parts, problems } = placed(
      saved,
      known({ "harnesses.limits": "shown" })
    )
    expect(parts.center).toEqual(["harnesses.limits"])
    expect(parts.left).toEqual([])
    expect(problems).toEqual([])
    expect(saved.center).toEqual([
      "workspaces.list",
      "harnesses.limits",
      "window.flow",
    ])
  })

  it("keep the update, the look's problems and the connection, last on the right when no part lists them, where a part does lists them", () => {
    // Banda's right lists them last.
    expect(DEFAULT_BAR.right.slice(-3)).toEqual(OWN)
    expect(placed(DEFAULT_BAR, known({})).parts.right.slice(-3)).toEqual(OWN)
    // A right of the Person's own, written before they were widgets, hides
    // none of them.
    const theirs = placed(
      { ...DEFAULT_BAR, right: ["harnesses.limits"] },
      known({
        "sidebar.counts": "shown",
        "harnesses.limits": "shown",
      })
    )
    expect(theirs.parts.right).toEqual(["harnesses.limits", ...OWN])
    expect(theirs.problems).toEqual([])
    // Listed, one stands where its part says, and only there.
    const moved = placed(
      { ...DEFAULT_BAR, left: ["window.connection"], right: ["window.update"] },
      known({})
    )
    expect(moved.parts.left).toEqual(["window.connection"])
    expect(moved.parts.right).toEqual(["window.update", "window.problems"])
    // A saved right that omits one still gets it unless `off` names it (#3920).
    const own = {
      ...DEFAULT_BAR,
      right: ["harnesses.limits", "window.problems"],
    }
    const limits = known({ "harnesses.limits": "shown" })
    expect(placed(own, limits).parts.right).toEqual([
      "harnesses.limits",
      "window.problems",
      "window.update",
      "window.connection",
    ])
    const taken = { ...own, off: ["window.update", "window.problems"] }
    expect(placed(taken, limits).parts.right).toEqual([
      "harnesses.limits",
      "window.problems",
      "window.connection",
    ])
    expect(
      placed(DEFAULT_BAR, known({})).parts.right.filter((id) =>
        OWN.includes(id)
      )
    ).toEqual(OWN)
  })
})

describe("what the Bar keeps in the tray (#2742, row 57)", () => {
  const clock = known({ "clock.now": "shown", "harnesses.limits": "shown" })

  it("keeps Update on the Bar until it leaves the default right and joins off (#5124)", () => {
    const bar = { ...DEFAULT_BAR, off: ["window.update"] }
    const right = placed(bar, clock).parts.right
    expect(right).toContain("clock.now")
    expect(right).toContain("window.update")
    const without = bar.right.filter((id) => id !== "window.update")
    expect(placed({ ...bar, right: without }, clock).parts.right).not.toContain(
      "window.update"
    )
  })

  it("keeps the clock in the tray even if the right lists it", () => {
    expect(DEFAULT_BAR.off).toEqual(["clock.now"])
    const bar = { ...DEFAULT_BAR, right: ["harnesses.limits", "clock.now"] }
    expect(placed(bar, clock).parts.right).toEqual(["harnesses.limits", ...OWN])
    // With none in the tray, the clock stands where its list puts it.
    expect(placed({ ...bar, off: [] }, clock).parts.right).toEqual([
      "harnesses.limits",
      "clock.now",
      ...OWN,
    ])
  })
})
