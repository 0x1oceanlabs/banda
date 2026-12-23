import { describe, expect, it } from "vitest"
import type { AppUpdate, UpdateState } from "@banda/contract/updates"
import {
  hoverOf,
  knownOf,
  lookedOf,
  lookedWords,
  type MachineUpdates,
  newestOf,
  plainOf,
  rowOf,
  titleOf,
  waitWords,
  worstOf,
} from "./machines"

const now = Date.UTC(2026, 10, 12, 9, 0)
const MINUTE = 60_000
const said = (more: Partial<UpdateState> = {}): UpdateState => ({
  running: "0.1.0-dev.640",
  newest: "0.1.0-dev.642",
  ...more,
})
const devbox = (more: Partial<MachineUpdates> = {}): MachineUpdates => ({
  host: "devbox",
  name: "devbox",
  icon: "server",
  away: false,
  ...more,
})
const waits = { turns: 0, terminals: 0, person: false }
const app: AppUpdate = {
  name: "Banda Dev",
  running: "0.1.0-dev.640",
  always: true,
  phase: "none",
}
const ready: AppUpdate = {
  ...app,
  phase: "ready",
  version: "0.1.0-dev.642",
}
/** What a Banda Dev whose machines said no day and no PR knows. */
const known = knownOf(app, [], now)

describe("a machine is up to date only on the newest version found", () => {
  const on = (running: string, newest = running) =>
    devbox({ said: said({ running, newest }) })

  it("one below the newest it found says its version, and what is out", () => {
    expect(rowOf(on("0.1.0-dev.640", "0.1.0-dev.642"), now)).toEqual({
      kind: "behind",
      from: "dev.640",
      status: "dev.640",
      why: "dev.642 is out.",
    })
  })

  it("one that found nothing above itself is behind what another found", () => {
    const stale = on("0.1.0-dev.640")
    expect(rowOf(stale, now)).toMatchObject({ kind: "ok" })
    expect(rowOf(stale, now, undefined, "0.1.0-dev.642")).toMatchObject({
      kind: "behind",
      why: "dev.642 is out.",
    })
    // What it found itself still counts where another found less.
    expect(
      rowOf(
        on("0.1.0-dev.640", "0.1.0-dev.642"),
        now,
        undefined,
        "0.1.0-dev.641"
      )
    ).toMatchObject({ kind: "behind", why: "dev.642 is out." })
  })

  it("one that said nothing yet is not said to be up to date", () => {
    expect(rowOf(devbox(), now)).toEqual({ kind: "behind" })
  })

  it("this machine that has not looked, or takes none, is not said to be up to date", () => {
    const bar = (more: Partial<UpdateState>) => {
      const machine = devbox({
        host: undefined,
        said: { running: "0.1.0-dev.640", ...more },
      })
      const row = rowOf(machine, now, undefined, "0.1.0-dev.640")
      return { row, worst: worstOf(app, [{ machine, row }]) }
    }
    const started = bar({})
    expect(started.row).toEqual({
      kind: "behind",
      from: "dev.640",
      status: "dev.640",
    })
    expect(started.worst).toEqual({
      kind: "quiet",
      title: "Not checked for updates yet",
    })
    expect(bar({ off: 'machine.toml says updates = "off"' }).worst).toEqual({
      kind: "quiet",
      title: "Banda Dev's updates are off",
    })
    const looked = { looked: now, newest: "0.1.0-dev.640" }
    expect(bar(looked).worst).toEqual({ kind: "quiet" })
  })

  it("this machine stopped says Stopped, and nothing of what it last said", () => {
    const here = devbox({
      host: undefined,
      away: true,
      stopped: true,
      said: said({
        running: "0.1.0-dev.640",
        newest: "0.1.0-dev.640",
        app: ready,
      }),
    })
    expect(rowOf(here, now)).toEqual({
      kind: "away",
      from: "dev.640",
      status: "Stopped",
    })
  })

  it("the title names no version on every machine while one is behind", () => {
    const rows = [on("0.1.0-dev.640"), on("0.1.0-dev.642")].map((machine) => ({
      machine,
      row: rowOf(machine, now, undefined, "0.1.0-dev.642"),
    }))
    expect(titleOf(rows, "0.1.0-dev.642", known)).toEqual({
      title: "Banda Dev dev.642",
    })
  })

  it("this machine out of reach is not said to be up to date, on the bar too", () => {
    const here = devbox({
      host: undefined,
      away: true,
      stopped: true,
      said: said({ running: "0.1.0-dev.640", newest: "0.1.0-dev.640" }),
    })
    const rows = [here, on("0.1.0-dev.642")].map((machine) => ({
      machine,
      row: rowOf(machine, now, undefined, "0.1.0-dev.642"),
    }))
    expect(titleOf(rows, "0.1.0-dev.642", known)).toEqual({
      title: "Banda Dev dev.642",
    })
    expect(worstOf(undefined, rows)).toEqual({
      kind: "quiet",
      title: "Banda is stopped on this machine",
    })
    // One behind, with nothing on its way: the hover says what is out.
    const behind = [on("0.1.0-dev.640", "0.1.0-dev.642")].map((machine) => ({
      machine: { ...machine, host: undefined },
      row: rowOf(machine, now),
    }))
    expect(worstOf(undefined, behind)).toEqual({
      kind: "quiet",
      title: "Banda dev.642 is out",
    })
  })

  it("Checked is when the last of the machines reached looked", () => {
    const looked = (at: number | undefined, more = {}) =>
      devbox({ said: said({ looked: at }), ...more })
    const [old, fresh] = [now - 40 * MINUTE, now - MINUTE]
    expect(lookedOf([looked(old), looked(fresh)])).toBe(old)
    // One away, or one that looks at nothing, holds it not.
    expect(lookedOf([looked(old, { away: true }), looked(fresh)])).toBe(fresh)
    expect(
      lookedOf([
        devbox({ said: said({ off: "brew updates Banda here" }) }),
        looked(fresh),
      ])
    ).toBe(fresh)
    // One reached that has not looked yet: not checked.
    expect(lookedOf([looked(undefined), looked(fresh)])).toBeUndefined()
  })
})

describe("a machine's row: one word, at most one button", () => {
  it("one away says Away, and nothing more", () => {
    expect(rowOf(devbox({ away: true, said: said() }), now)).toEqual({
      kind: "away",
      from: "dev.640",
      status: "Away",
    })
  })

  it("one downloading shows how far", () => {
    const row = rowOf(
      devbox({
        said: said({
          taking: { version: "0.1.0-dev.642", share: 0.5, size: 68_000_000 },
        }),
      }),
      now
    )
    expect(row).toMatchObject({
      kind: "taking",
      to: "dev.642",
      share: 0.5,
      status: "34 of 68 MB",
    })
    expect(row.act).toBeUndefined()
  })

  it("a copy waiting for Agents says so, with no button: it updates by itself", () => {
    const row = rowOf(
      devbox({
        said: said({
          ready: "0.1.0-dev.642",
          waits: { ...waits, turns: 2, terminals: 1 },
        }),
      }),
      now
    )
    expect(row).toMatchObject({
      kind: "waits",
      to: "dev.642",
      status: "After 2 Agents",
      why: "Updates by itself once 2 Agents finish and its terminal closes.",
    })
    expect(row.act).toBeUndefined()
  })

  it("one set to ask has its Update", () => {
    const row = rowOf(
      devbox({
        said: said({
          ready: "0.1.0-dev.642",
          takes: "ask",
          waits: { ...waits, person: true },
        }),
      }),
      now
    )
    expect(row).toMatchObject({ kind: "ready", act: "update", engine: true })
  })

  it("one on the newest is Up to date", () => {
    expect(
      rowOf(devbox({ said: said({ running: "0.1.0-dev.642" }) }), now)
    ).toEqual({ kind: "ok", from: "dev.642", status: "Up to date" })
  })

  it("a failure says it in words, with the program's text behind Details", () => {
    expect(
      rowOf(devbox({ said: said({ failed: "fetch failed: ENOTFOUND" }) }), now)
    ).toMatchObject({
      kind: "failed",
      status: "Couldn't update",
      why: "Couldn't reach the releases. Check the connection.",
      details: "fetch failed: ENOTFOUND",
      act: "retry",
    })
  })

  it("an engine older than its own updates says to update it once by hand", () => {
    expect(rowOf(devbox({ refused: true }), now)).toMatchObject({
      kind: "off",
      status: "Update by hand",
    })
  })
})

describe("this machine's row holds this window's app, as its engine says it", () => {
  const here = devbox({ host: undefined, name: "M1PRO", icon: "laptop" })
  /** This machine, whose engine says `more` and what its app does. */
  const with_ = (app: AppUpdate, more: Partial<UpdateState> = {}) => ({
    ...here,
    said: said({ ...more, app }),
  })
  const copy = { ready: "0.1.0-dev.642", waits }

  it("an app ready is one Update, and the engine goes with it where it is ready", () => {
    expect(rowOf(with_(ready), now)).toMatchObject({
      kind: "ready",
      act: "update",
      app: true,
      engine: false,
    })
    expect(rowOf(with_(ready, copy), now)).toMatchObject({
      act: "update",
      app: true,
      engine: true,
    })
  })

  it("a machine held to a version its Person chose offers no app's Update", () => {
    expect(
      rowOf(with_(ready, { chosen: "0.1.0-dev.641" }), now).act
    ).toBeUndefined()
  })

  it("another machine's app is its own window's to show", () => {
    const there = devbox({
      said: said({ running: "0.1.0-dev.642", app: ready }),
    })
    expect(rowOf(there, now)).toMatchObject({ kind: "ok" })
  })

  it("an app that could not is no program's text on the bar: words, and Details", () => {
    const failed: AppUpdate = {
      ...app,
      phase: "failed",
      why: "The first frame must be hello with a token this engine knows.",
    }
    expect(rowOf(with_(failed), now)).toMatchObject({
      kind: "failed",
      why: "Banda lost touch with itself for a moment.",
      details: "The first frame must be hello with a token this engine knows.",
      act: "retry",
    })
  })

  it("Installing, then Restarting, with no button", () => {
    for (const [phase, word] of [
      ["installing", "Installing"],
      ["restarting", "Restarting"],
    ] as const) {
      expect(rowOf(with_({ ...ready, phase }, copy), now)).toEqual({
        kind: "updating",
        from: "dev.640",
        to: "dev.642",
        status: word,
        why: "Banda restarts by itself in a moment.",
      })
    }
  })

  it("the bar turns, and the title names the version", () => {
    const row = rowOf(with_({ ...ready, phase: "installing" }, copy), now)
    const rows = [{ machine: here, row }]
    expect(worstOf(ready, rows)).toEqual({
      kind: "updating",
      version: "dev.642",
    })
    expect(titleOf(rows, undefined, known).title).toBe("Updating to dev.642")
  })

  it("an engine that stops with the app is asked nothing: the app's restart takes it", () => {
    const restart = { ...waits, restart: "it restarts with Banda" }
    const there = with_(ready, { ...copy, waits: restart, with_app: true })
    expect(rowOf(there, now)).toMatchObject({
      kind: "ready",
      act: "update",
      app: true,
      engine: false,
    })
  })

  it("an Update the engine holds for the Agents says so, with Restart now", () => {
    const held = with_(ready, { with_app: true, held: true })
    expect(rowOf(held, now, 2)).toEqual({
      kind: "waits",
      from: "dev.640",
      to: "dev.642",
      status: "After 2 Agents",
      why: "Updates by itself once 2 Agents finish.",
      act: "restart",
    })
    // Another machine's, by what its engine says it waits for.
    const there = devbox({
      said: said({
        ...copy,
        takes: "ask",
        held: true,
        waits: { ...waits, turns: 1 },
      }),
    })
    expect(rowOf(there, now)).toMatchObject({
      kind: "waits",
      status: "After 1 Agent",
    })
  })

  it("an Update held while the engine drains offers Restart now, and the head says until when", () => {
    const drains = { ...waits, turns: 2, drains_until: now + 7.5 * MINUTE }
    const held = with_(ready, { with_app: true, held: true, waits: drains })
    const row = rowOf(held, now, 2)
    expect(row).toEqual({
      kind: "waits",
      from: "dev.640",
      to: "dev.642",
      status: "Waits",
      why: "Restart now stops the 2 Agents, and Banda goes on with their turns once.",
      act: "restart",
      restarting: "Restarting once 2 Agents finish · new turns wait 8 min",
    })
    const rows = [{ machine: held, row }]
    expect(worstOf(undefined, rows)).toEqual({
      kind: "waits",
      restarting: "Restarting once 2 Agents finish · new turns wait 8 min",
    })
    // The drain over, it cut none: it waits on, and Restart now stays.
    const on = rowOf(held, now + 8 * MINUTE, 2)
    expect(on).toMatchObject({ status: "After 2 Agents", act: "restart" })
    expect(on.restarting).toBeUndefined()
    // The engine waits for turns this window does not count too.
    expect(rowOf(held, now + 8 * MINUTE, 0)).toMatchObject({ act: "restart" })
    expect(rowOf(held, now, 0)).toMatchObject({ act: "restart" })
    const done = with_(ready, {
      held: true,
      waits: { ...drains, turns: 0 },
    })
    expect(rowOf(done, now, 0).act).toBeUndefined()
  })
})

describe("what a copy in place waits for", () => {
  it("counts the Agents, the terminals and the keys", () => {
    expect(waitWords({ ...waits, turns: 1 }, now)).toBe(
      "Updates by itself once its Agent finishes."
    )
    const until = now + 7 * MINUTE
    const clock = new Date(until).toLocaleTimeString("en-GB", {
      hour: "2-digit",
      minute: "2-digit",
    })
    expect(
      waitWords({ ...waits, turns: 2, terminals: 1, typed_until: until }, now)
    ).toBe(
      `Updates by itself once 2 Agents finish, its terminal closes and no one types there until ${clock}.`
    )
  })

  it("nothing holding it needs no line", () => {
    expect(waitWords({ ...waits, typed_until: now - MINUTE }, now)).toBe(
      undefined
    )
  })
})

describe("the bar's icon and the title", () => {
  const row = (machine: MachineUpdates) => ({
    machine,
    row: rowOf(machine, now),
  })
  const waiting = row(
    devbox({
      said: said({ ready: "0.1.0-dev.642", waits: { ...waits, turns: 2 } }),
    })
  )
  const failing = row(
    devbox({
      host: "m1pro",
      name: "m1pro",
      said: said({ failed: "No network" }),
    })
  )
  const ok = row(devbox({ said: said({ running: "0.1.0-dev.642" }) }))

  it("says the worst: failed, then ready, and no pill", () => {
    expect(worstOf(ready, [waiting, failing])).toEqual({
      kind: "failed",
      name: "m1pro",
    })
    expect(worstOf(app, [waiting])).toEqual({
      kind: "ready",
      version: "dev.642",
    })
    expect(worstOf(app, [ok])).toEqual({ kind: "quiet" })
  })

  it("the title says it in one line", () => {
    expect(titleOf([waiting, failing], undefined, known).title).toBe(
      "Couldn't update m1pro"
    )
    expect(titleOf([waiting, ok], undefined, known).title).toBe(
      "Banda Dev dev.642 is ready"
    )
    expect(titleOf([ok], "0.1.0-dev.642", known)).toEqual({
      title: "Banda Dev is up to date",
      say: "dev.642",
    })
  })

  it("the newest is the highest any machine found, one away too", () => {
    const here = devbox({ host: undefined, said: said() })
    expect(newestOf(app, [here])).toBe("0.1.0-dev.642")
    const ahead = devbox({
      away: true,
      said: said({ running: "0.1.0-dev.650", newest: "0.1.0-dev.650" }),
    })
    expect(newestOf(app, [here, ahead])).toBe("0.1.0-dev.650")
    // Before any look: what this window's app runs.
    expect(newestOf(app, [devbox()])).toBe("0.1.0-dev.640")
    expect(lookedWords(now - 3 * MINUTE, now)).toBe("Checked 3m ago")
  })

  it("words a few failures the Person can act on", () => {
    expect(
      plainOf("0.1.0-dev.827 did not start, so 0.1.0-dev.826 is back")
    ).toBe("The new version didn't start, so the one before is back.")
    expect(plainOf("no room on devbox (needs 180 MB)")).toBe(
      "Not enough disk space."
    )
    expect(plainOf("sha512 mismatch")).toBe("The download was broken.")
    expect(plainOf("odd")).toBe("Something went wrong.")
  })
})

describe("a version is said by its number, its day and its PRs (ADR 0141, decision 1)", () => {
  // The mock's day: 1763 is out today with two PRs, after 1751.
  const today = Date.UTC(2026, 11, 1, 9, 0)
  const notes = { day: "2026-12-01", prs: [1975, 1984] }
  const on = (name: string, running: string, built: string, more = {}) =>
    devbox({
      host: name === "arc" ? undefined : name,
      name,
      said: said({ running, built, newest: "0.1763.0", notes, ...more }),
    })
  const arc = on("arc", "0.1751.0", "2026-11-28", {
    ready: "0.1763.0",
    waits: { ...waits, person: true },
  })
  const mac = on("mac", "0.1751.0", "2026-11-28")
  const rowsOf = (machines: MachineUpdates[]) =>
    machines.map((machine) => ({
      machine,
      row: rowOf(machine, today, undefined, "0.1763.0"),
    }))

  it("the head names the version ready, its day and its PRs under it", () => {
    const machines = [arc, on("devbox", "0.1763.0", "2026-12-01"), mac]
    const rows = rowsOf(machines)
    const knows = knownOf(app, machines, today)
    expect(titleOf(rows, "0.1763.0", knows)).toEqual({
      title: "Banda Dev 1763 is ready",
      say: "today",
      prs: [1975, 1984],
    })
    // A machine behind says its number alone; the days are in its hover.
    expect(rows[2]!.row).toMatchObject({
      status: "1751",
      why: "1763 is out.",
    })
    expect(hoverOf(rows[2]!.row, knows)).toBe("1751 · 28 Nov")
    expect(hoverOf(rows[0]!.row, knows)).toBe("1751 · 28 Nov → 1763 · today")
    expect(worstOf(app, [rows[2]!])).toEqual({
      kind: "quiet",
      title: "Banda Dev 1763 is out",
    })
  })

  it("once every machine is up to date, the line under says which version", () => {
    const machines = [on("arc", "0.1763.0", "2026-12-01")]
    const knows = knownOf(app, machines, today + 24 * 60 * MINUTE)
    expect(titleOf(rowsOf(machines), "0.1763.0", knows)).toEqual({
      title: "Banda Dev is up to date",
      say: "1763 · 1 Dec",
      prs: [1975, 1984],
    })
  })

  it("a release whose notes say nothing shows the head without them", () => {
    const machines = [{ ...arc, said: { ...arc.said!, notes: undefined } }]
    expect(
      titleOf(rowsOf(machines), "0.1763.0", knownOf(app, machines, today))
    ).toEqual({ title: "Banda Dev 1763 is ready" })
  })

  it("a build from a checkout says Banda Local and no number", () => {
    // A build by hand runs the workspace's version, a packed one its own.
    for (const running of ["0.1.0", "0.0.0-local"]) {
      const local: AppUpdate = { name: "Banda Local", running, phase: "none" }
      const here = devbox({
        host: undefined,
        said: {
          running,
          off: "A checkout's build never updates itself",
          app: local,
        },
      })
      const row = rowOf(here, today)
      expect(row).toMatchObject({ kind: "off", status: "Off" })
      expect(row.from).toBeUndefined()
      const knows = knownOf(local, [here], today)
      expect(hoverOf(row, knows)).toBeUndefined()
      const rows = [{ machine: here, row }]
      expect(titleOf(rows, running, knows)).toEqual({ title: "Banda Local" })
      const ok = [{ machine: here, row: { ...row, kind: "ok" as const } }]
      expect(titleOf(ok, running, knows)).toEqual({
        title: "Banda Local is up to date",
      })
    }
  })
})
