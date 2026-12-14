import type { Engine } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { followSites, type Sites } from "./machine-sites"

/** arc's engine: its own `browser.toml`, which a write through it
 * changes and then says so, as `keys.settings_set` does. */
function arc(sites: Record<string, string>) {
  let changed: ((piece: { file: string }) => void) | undefined
  const engine = {
    call: vi.fn(async (method: string, params: { file: string }) => {
      expect(method).toBe("keys.settings_read")
      expect(params.file).toBe("browser.toml")
      return { values: { tabs: "top", sites: { ...sites } } }
    }),
    stream: vi.fn(
      (
        _project: unknown,
        method: string,
        _params: unknown,
        piece: (said: { file: string }) => void
      ) => {
        expect(method).toBe("keys.settings_changed")
        changed = piece
        // It says each machine file as it is, first.
        queueMicrotask(() => piece({ file: "browser.toml" }))
        return () => (changed = undefined)
      }
    ),
  }
  return {
    engine: engine as unknown as Engine,
    /** A site written on arc, as Settings' writer sends it there. */
    write: (site: string, rule: string) => {
      sites[site] = rule
      changed?.({ file: "browser.toml" })
    },
    /** Another file of arc's changed. */
    other: () => changed?.({ file: "agents.toml" }),
    reads: () => engine.call.mock.calls.length,
    following: () => changed !== undefined,
  }
}

const settle = () => new Promise((done) => setTimeout(done, 0))

/** A stream of `keys.settings_changed` that says `browser.toml` as it is,
 * first, and nothing after. */
const saysFirst = (
  _project: unknown,
  _method: string,
  _params: unknown,
  piece: (said: { file: string }) => void
) => {
  piece({ file: "browser.toml" })
  return () => {}
}

test("with another machine picked, Settings' sites are that machine's, read through its engine, and a site added there is read again from there (#1756)", async () => {
  // This device's own look has no sites; arc allows github.com.
  const there = arc({ "github.com": "allow" })
  const heard: Sites[] = []
  const stop = followSites(there.engine, (sites) => heard.push(sites))
  await settle()
  expect(heard).toEqual([{ "github.com": "allow" }])

  // A site added on arc lands in arc's file, and the list follows it.
  there.write("gitlab.com", "deny")
  await settle()
  expect(heard.at(-1)).toEqual({ "github.com": "allow", "gitlab.com": "deny" })

  // A change of the file that leaves the sites says nothing new.
  there.write("gitlab.com", "deny")
  await settle()
  expect(heard).toHaveLength(2)

  // Another file's change reads nothing again.
  const reads = there.reads()
  there.other()
  await settle()
  expect(there.reads()).toBe(reads)

  // Once Settings shows another machine, nothing more is heard from arc.
  stop()
  expect(there.following()).toBe(false)
})

test("a machine away says nothing, and a read with no rule it knows says none", async () => {
  const away = {
    call: async () => {
      throw new Error("arc is away")
    },
    stream: saysFirst,
  } as unknown as Engine
  const heard: Sites[] = []
  followSites(away, (sites) => heard.push(sites))
  await settle()
  expect(heard).toEqual([])

  const empty = {
    call: async () => ({
      values: { tabs: "top", sites: { "x.com": "block" } },
    }),
    stream: saysFirst,
  } as unknown as Engine
  followSites(empty, (sites) => heard.push(sites))
  await settle()
  expect(heard).toEqual([{}])
})

test("of two reads at once, only the newer is heard, however they answer", async () => {
  const answers: ((sites: Record<string, string>) => void)[] = []
  let changed: ((said: { file: string }) => void) | undefined
  const engine = {
    call: () =>
      new Promise((done) =>
        answers.push((sites) => done({ values: { sites } }))
      ),
    stream: (
      _p: unknown,
      _m: string,
      _a: unknown,
      piece: (said: { file: string }) => void
    ) => {
      changed = piece
      return () => {}
    },
  } as unknown as Engine
  const heard: Sites[] = []
  followSites(engine, (sites) => heard.push(sites))
  changed?.({ file: "browser.toml" })
  changed?.({ file: "browser.toml" })
  answers[1]?.({ "github.com": "deny" })
  answers[0]?.({ "github.com": "allow" })
  await settle()
  expect(heard).toEqual([{ "github.com": "deny" }])
})
