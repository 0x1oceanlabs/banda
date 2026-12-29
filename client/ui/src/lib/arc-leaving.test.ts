import type { ProjectId } from "@banda/contract"
import { expect, it } from "vitest"
import type { Listed, Lists } from "../pane"
import {
  leavesOf,
  leavingWords,
  loses,
  otherArcs,
  trustedOn,
} from "./arc-leaving"

const [SITE, DOCS, HOME] = ["site", "docs", "home"] as ProjectId[]
const nameOf = (project: ProjectId) =>
  ({ [SITE]: "Site", [DOCS]: "Docs", [HOME]: "Home" })[project]

const item = (id: string, more: Partial<Listed> = {}) =>
  ({ id, title: id, mark: "rest", changed: 0, ...more }) as Listed
const arc = (id: string, of: Listed["arc"] = {}, more: Partial<Listed> = {}) =>
  item(id, { arc: of, ...more })

const always = () => true
/** `listed` as `lists` find it; one in none stands in Site. */
const found = (lists: Lists, listed: Listed) => {
  const at = Object.entries(lists).find(([, all]) => all?.includes(listed))
  return { project: (at?.[0] ?? SITE) as ProjectId, listed }
}
const words = (lists: Lists, of: Listed, to?: Listed) =>
  leavingWords(
    leavesOf(lists, found(lists, of), always),
    to && found(lists, to),
    nameOf
  )

it("says what becomes of the Tasks it leads and hears of", () => {
  const banda = arc("banda arc", { every: true })
  const cloud = arc("cloud arc")
  const led = ["a", "b"].map((id) => item(id, { parent: banda.id }))
  const lists = { [HOME]: [banda, cloud], [SITE]: led } as Lists
  expect(words(lists, banda)).toBe(
    "It leads 2 Tasks and hears of all the others. They go on, but no Arc hears of them all."
  )
  expect(words(lists, banda, cloud)).toBe(
    "It leads 2 Tasks and hears of all the others. They go on, and cloud arc hears of them."
  )
  // One that names its Projects hears of those and its own alone.
  const site = arc("site arc", { hears: [SITE] })
  expect(words(lists, banda, site)).toMatch(
    /and site arc hears of those in Site\.$/
  )

  // Another hears of all: only what it leads is lost.
  const other = arc("other", { every: true })
  const both = { ...lists, [DOCS]: [other] } as Lists
  expect(words(both, banda)).toBe(
    "It leads 2 Tasks. They go on, but no Arc leads them."
  )
  const one = { [HOME]: [banda, other], [SITE]: [led[0]] } as Lists
  expect(words(one, banda, other)).toBe(
    "It leads 1 Task. It goes on, and other leads it."
  )
})

it("says that it alone hears, of every Task or of the Projects it names", () => {
  const banda = arc("banda arc", { every: true })
  const cloud = arc("cloud arc")
  const lists = { [HOME]: [banda, cloud] } as Lists
  expect(words(lists, banda)).toBe(
    "It is the only Arc that hears of all your Tasks."
  )
  expect(words(lists, banda, cloud)).toBe(
    "cloud arc will hear of all your Tasks."
  )
  const some = arc("some", { every: true, hears: [SITE] })
  const named = { [DOCS]: [some], [HOME]: [cloud] } as Lists
  expect(words(named, some)).toBe(
    "It is the only Arc that hears of all in Site and Docs."
  )
  expect(words(named, some, cloud)).toBe(
    "cloud arc will hear of all your Tasks."
  )
  const led = item("a", { parent: some.id })
  expect(words({ ...named, [SITE]: [led] } as Lists, some)).toBe(
    "It leads 1 Task and hears of all in Site and Docs. They go on, but no Arc hears of them all."
  )
})

it("loses nothing where it leads none and another hears as much", () => {
  const some = arc("some", { every: true, hears: [SITE] })
  const quiet = arc("quiet")
  const banda = arc("banda arc", { every: true })
  const lists = { [HOME]: [some, quiet, banda] } as Lists
  expect(loses(leavesOf(lists, found(lists, some), always))).toBe(false)
  expect(loses(leavesOf(lists, found(lists, quiet), always))).toBe(false)
  expect(loses(leavesOf(lists, found(lists, banda), always))).toBe(true)
  // An archived Task, another Arc and another member's Arc count for none.
  const put = {
    [HOME]: [
      quiet,
      item("old", { parent: quiet.id, archived: true }),
      arc("child", {}, { parent: quiet.id }),
      arc("hers", { of: "ann" as never }),
      arc("away", {}, { archived: true }),
    ],
  } as Lists
  expect(loses(leavesOf(put, found(put, quiet), always))).toBe(false)
  expect(otherArcs(put, quiet, always).map(({ listed }) => listed.id)).toEqual([
    "child",
  ])
  // In the Archive it hears of nothing already.
  const gone = arc("gone", { every: true }, { archived: true })
  expect(loses(leavesOf(put, found(put, gone), always))).toBe(false)
  // Nor in a Project not trusted.
  expect(loses(leavesOf(lists, found(lists, banda), () => false))).toBe(false)
  // Put there for its Person alone a Task goes on, so its Arc loses it.
  const hid = item("hid", { parent: quiet.id, archived: "mine" })
  const has = { [HOME]: [quiet, hid] } as Lists
  expect(loses(leavesOf(has, found(has, quiet), always))).toBe(true)
  // And an Arc put there so hears on, and none is handed to it.
  const mine = arc("mine", { every: true }, { archived: "mine" })
  const own = { [HOME]: [mine, quiet] } as Lists
  expect(loses(leavesOf(own, found(own, mine), always))).toBe(true)
  const two = { [HOME]: [mine, banda] } as Lists
  expect(loses(leavesOf(two, found(two, banda), always))).toBe(false)
  expect(otherArcs(two, banda, always)).toEqual([])
})

it("takes an Arc for one that hears unless its Project is listed as not trusted", () => {
  const trusted = trustedOn([
    { projects: [{ id: SITE, trusted: true }] },
    { projects: [{ id: DOCS, trusted: false }] },
  ])
  // Home stands for one of no folder, which no machine lists.
  expect([SITE, DOCS, HOME].map(trusted)).toEqual([true, false, true])
})
