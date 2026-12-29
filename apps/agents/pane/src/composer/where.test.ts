import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Machine } from "@banda/core/react"
import { expect, test } from "vitest"
import { type Group, groupsOf, machinesOffered, projectsOffered } from "./where"

const project = (id: string, source?: string) =>
  ({
    id: id as ProjectId,
    name: id,
    folder: `/${id}`,
    pinned: false,
    archived: false,
    sees_others: false,
    sign: { kind: "letters", text: id[0]!.toUpperCase(), picked: false },
    trusted: true,
    scratch: false,
    missing: false,
    ...(source && { source }),
  }) satisfies ProjectSummary

const arc = { name: "arc", icon: "server" } as const

test("the Window's machines are offered, this one first, and one that has not said its No Project", () => {
  const machines: Machine[] = [
    { machine: "m0" as ProjectId, state: "live", projects: [project("work")] },
    {
      host: "arc",
      named: arc,
      machine: "m1" as ProjectId,
      state: "away",
      away: 5,
      projects: [project("banda")],
    },
    { host: "devbox", named: arc, state: "live", projects: [] },
  ]
  const groups = groupsOf(machines, {
    host: undefined,
    away: false,
    machine: "m0" as ProjectId,
    projects: [],
  })
  expect(
    groups.map(({ host, named, away, machine, projects }) => [
      host,
      named?.name,
      away,
      machine,
      projects.map((one) => one.id),
    ])
  ).toEqual([
    [undefined, undefined, false, "m0", ["work"]],
    ["arc", "arc", true, "m1", ["banda"]],
    ["devbox", "arc", false, undefined, []],
  ])
})

test("on another machine, the picker has that machine's No Project as soon as its own engine names it", () => {
  const machines: Machine[] = [
    { machine: "m0" as ProjectId, state: "live", projects: [] },
    { host: "arc", named: arc, state: "live", projects: [] },
  ]
  const own = {
    host: "arc",
    away: false,
    machine: "m1" as ProjectId,
    projects: [],
  }
  expect(groupsOf(machines, own).map((group) => group.machine)).toEqual([
    "m0",
    "m1",
  ])
})

test("on another machine whose engine names a No Project of an ID the Window shows already, as this machine's, the picker offers it there only", () => {
  // arc is a copy of this machine's Banda: the Window withheld its No
  // Project, which a pick would open here.
  const machines: Machine[] = [
    { machine: "m0" as ProjectId, state: "live", projects: [project("work")] },
    { host: "arc", named: arc, state: "live", projects: [project("banda")] },
  ]
  const own = {
    host: "arc",
    away: false,
    machine: "m0" as ProjectId,
    projects: [],
  }
  expect(
    groupsOf(machines, own).map(({ host, machine }) => [host, machine])
  ).toEqual([
    [undefined, "m0"],
    ["arc", undefined],
  ])
})

test("outside a Window the picker has its own engine's Projects alone", () => {
  const own = {
    host: "arc",
    away: false,
    machine: "m1" as ProjectId,
    projects: [project("banda")],
  }
  expect(groupsOf(undefined, own)).toEqual([own])
})

const here: Group = {
  away: false,
  machine: "m0" as ProjectId,
  projects: [project("banda", "g1"), project("notes"), project("acme", "g3")],
}
const mac: Group = {
  host: "mac",
  named: { name: "m1pro", icon: "desktop" },
  away: false,
  machine: "m1" as ProjectId,
  projects: [
    { ...project("mac-banda", "g1"), name: "banda" },
    { ...project("mac-notes"), name: "notes" },
    project("oceanlabs", "g4"),
  ],
}
const box: Group = {
  host: "box",
  away: true,
  since: new Date(2026, 11, 29, 14, 2).getTime(),
  machine: "m2" as ProjectId,
  projects: [project("only-there", "g9")],
}

test("the Projects are those of its machine, then those only another that answers has, once each by their source", () => {
  const offers = (host?: string) =>
    projectsOffered([here, mac, box], host).map(({ project, on }) => [
      project.id,
      on?.host,
    ])
  // With no source it is known on its own machine alone, by no name.
  expect(offers()).toEqual([
    ["banda", undefined],
    ["notes", undefined],
    ["acme", undefined],
    ["mac-notes", "mac"],
    ["oceanlabs", "mac"],
  ])
  const other = { ...mac, host: "other", projects: [project("o2", "g4")] }
  expect(
    projectsOffered([here, mac, other], undefined).map((one) => one.project.id)
  ).toEqual(["banda", "notes", "acme", "mac-notes", "oceanlabs"])
})

test("two folders of one source on one machine are both offered, told apart where their names are one", () => {
  const twice = [
    project("a", "g1"),
    { ...project("b", "g1"), name: "a" },
    project("c"),
  ]
  const twins = (groups: Group[]) =>
    projectsOffered(groups, undefined).map(({ project, twin }) => [
      project.id,
      twin,
    ])
  const both = [
    ["a", true],
    ["b", true],
    ["c", false],
  ]
  expect(twins([{ ...here, projects: twice }])).toEqual(both)
  expect(
    twins([
      { ...here, projects: [] },
      { ...mac, projects: twice },
    ])
  ).toEqual(both)
})

test("a machine takes the same Project there, or says why it cannot; none is taken along in none", () => {
  const offers = (picked: ProjectSummary | undefined | null) =>
    machinesOffered([here, mac, box], undefined, picked, box.since).map(
      ({ to, why }) => to ?? why ?? "on"
    )
  expect(offers(here.projects[0])).toEqual([
    "on",
    "mac-banda",
    "away since 14:02",
  ])
  // Of one name, with no source to say they are one.
  expect(offers(here.projects[1])[1]).toBe("no notes there")
  expect(offers(here.projects[2])[1]).toBe("no acme there")
  expect(offers(null)).toEqual(["on", "m1", "away since 14:02"])
  // Its own machine does not list it, as one archived: it stays.
  expect(offers(undefined)[1]).toBe("no such Project there")
  const silent = { ...mac, machine: undefined }
  expect(machinesOffered([here, silent], undefined, null)[1]?.why).toBe(
    "has not answered yet"
  )
})
