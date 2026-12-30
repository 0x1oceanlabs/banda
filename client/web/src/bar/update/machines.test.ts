import { describe, expect, it } from "vitest"
import type { AppUpdate, UpdateState } from "@banda/contract/updates"
import {
  headOf,
  hoverHead,
  hoverOf,
  knownOf,
  lookedOf,
  lookedWords,
  type MachineUpdates,
  newestOf,
  plainOf,
  rowOf,
  shownOn,
  terminalsOf,
  waitWords,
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
      const row = rowOf(machine, now)
      return { row, head: headOf([{ machine, row }], app, now) }
    }
    const started = bar({})
    expect(started.row).toEqual({
      kind: "behind",
      from: "dev.640",
    })
    expect(started.head).toMatchObject({
      look: "quiet",
      title: "Not checked for updates yet",
    })
    expect(
      bar({ off: 'machine.toml says updates = "off"' }).head
    ).toMatchObject({
      look: "quiet",
      title: "Banda Dev's updates are off",
    })
    const looked = { looked: now, newest: "0.1.0-dev.640" }
    expect(bar(looked).head).toMatchObject({ look: "ok" })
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
    expect(headOf(rows, app, now)).toMatchObject({
      look: "quiet",
      title: "Banda Dev dev.642 is out",
      say: "devbox runs dev.640",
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
    expect(headOf(rows, undefined, now)).toMatchObject({
      look: "quiet",
      title: "Banda is stopped on this machine",
    })
    // One behind, with nothing on its way: the hover says what is out.
    const behind = [on("0.1.0-dev.640", "0.1.0-dev.642")].map((machine) => ({
      machine: { ...machine, host: undefined },
      row: rowOf(machine, now),
    }))
    expect(headOf(behind, undefined, now)).toMatchObject({
      look: "quiet",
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

  it("a copy waiting for Agents says so, and can stop them", () => {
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
      status: "2 Agents",
      why: "Updates by itself once 2 Agents finish and its terminal closes.",
      turns: 2,
      act: "stop",
    })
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
  const here = devbox({
    host: undefined,
    name: "M1PRO",
    icon: "laptop",
    inApp: true,
  })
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

  it("a window older than its engine is never up to date, and its row says the window's version (#5831)", () => {
    const old = { ...app, running: "0.6261.0" }
    const moved = (more: Partial<UpdateState> = {}, of: AppUpdate = old) =>
      with_(of, { running: "0.6282.0", newest: "0.6282.0", ...more })
    const row = {
      kind: "behind",
      from: "6261",
      status: "6261",
      why: "This window is older than its engine, which runs 6282.",
      window: true,
    }
    expect(rowOf(moved(), now)).toEqual(row)
    // The engine is behind too, and one that says it updated to 6261.
    expect(rowOf(moved({ newest: "0.6283.0" }), now)).toEqual(row)
    const updated: AppUpdate = { ...old, phase: "updated", from: "0.6260.0" }
    expect(rowOf(moved({}, updated), now)).toEqual(row)
    expect(
      headOf(
        [{ machine: moved({}, updated), row: rowOf(moved({}, updated), now) }],
        updated,
        now
      )
    ).toMatchObject({ look: "quiet", say: "This window runs 6261" })
    // One held to a version takes no app along, and says so all the same.
    const chosen = { chosen: "0.6282.0" }
    const inPlace: AppUpdate = { ...old, phase: "ready", version: "0.6283.0" }
    expect(rowOf(moved(chosen, inPlace), now)).toEqual(row)
    // A browser at its door runs its engine's page, not the app's.
    expect(rowOf({ ...moved(), inApp: false }, now)).toMatchObject({
      kind: "ok",
      from: "6282",
    })
    const door = { ...moved({}, updated), inApp: false }
    expect(rowOf(door, now)).toMatchObject({ why: "Updated just now." })
    // What its engine alone moves to is not where the window goes.
    const ready = { ready: "0.6283.0", waits: { ...waits, turns: 2 } }
    expect(rowOf(moved(ready), now)).toMatchObject({
      kind: "waits",
      from: "6282",
      to: "6283",
      why: "Updates by itself once 2 Agents finish. This window runs 6261.",
      act: "stop",
    })
    // Nor does it hide what the engine waits for, once its Person said
    // Update, or as the app has just updated.
    for (const machine of [
      moved({ ...ready, held: true }),
      moved(ready, updated),
    ])
      expect(rowOf(machine, now)).toMatchObject({
        kind: "waits",
        why: "Updates by itself once 2 Agents finish. This window runs 6261.",
        act: "stop",
      })
    const failed: AppUpdate = { ...old, phase: "failed", why: "no space left" }
    const broke = rowOf(moved({ ready: "0.6283.0", waits }, failed), now)
    expect(broke).toMatchObject({
      kind: "failed",
      from: "6282",
      why: "Not enough disk space. This window runs 6261.",
    })
    expect(broke.to).toBeUndefined()
    // Nothing holds the engine: it still says it moves by itself.
    const machine = moved({ ready: "0.6283.0", waits })
    expect(
      headOf([{ machine, row: rowOf(machine, now) }], old, now)
    ).toMatchObject({
      title: "Banda Dev 6283 is ready",
      say: "Updates by itself in a moment. This window runs 6261.",
    })
    // One as new as its engine, or newer, says nothing of itself.
    for (const running of ["0.6282.0", "0.6283.0"])
      expect(rowOf(moved({}, { ...old, running }), now)).toMatchObject({
        kind: "ok",
        from: "6282",
      })
  })

  it("the head names this window, as one looks at it, not its machine", () => {
    const old = { ...app, running: "0.6261.0" }
    const mac = with_(old, { running: "0.6282.0", newest: "0.6283.0" })
    const there = devbox({
      said: said({ running: "0.6282.0", newest: "0.6283.0" }),
    })
    const rows = [mac, there].map((machine) => ({
      machine,
      row: rowOf(machine, now, undefined, "0.6283.0"),
    }))
    expect(headOf(rows.slice(0, 1), old, now)).toMatchObject({
      look: "quiet",
      title: "Banda Dev 6283 is out",
      say: "This window runs 6261",
      act: "check",
    })
    expect(headOf(rows, old, now).say).toBe("M1PRO and devbox run an older one")
    // Its engine moved, and has not looked yet: what it runs is out.
    const fresh = with_(old, { running: "0.6282.0", newest: undefined })
    const row = rowOf(fresh, now)
    expect(headOf([{ machine: fresh, row }], old, now)).toMatchObject({
      title: "Banda Dev 6282 is out",
      say: "This window runs 6261",
    })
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
    expect(headOf([{ machine: here, row }], ready, now)).toEqual({
      look: "updating",
      title: "Updating to dev.642",
      say: "Banda restarts by itself in a moment",
      on: [],
    })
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

  it("an Update the engine holds for the Agents says so, and can stop them", () => {
    const held = with_(ready, { with_app: true, held: true })
    expect(rowOf(held, now, 2)).toEqual({
      kind: "waits",
      from: "dev.640",
      to: "dev.642",
      status: "2 Agents",
      why: "Updates by itself once 2 Agents finish.",
      turns: 2,
      act: "stop",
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
      status: "1 Agent",
    })
  })

  it("an Update held while the engine drains says for how long new turns wait", () => {
    const drains = { ...waits, turns: 2, drains_until: now + 7.5 * MINUTE }
    const held = with_(ready, { with_app: true, held: true, waits: drains })
    const row = rowOf(held, now, 2)
    expect(row).toMatchObject({ kind: "waits", act: "stop", drains: 8 })
    const rows = [{ machine: held, row }]
    expect(headOf(rows, ready, now)).toMatchObject({
      look: "waits",
      title: "dev.642 waits for 2 Agents",
      say: "Once they finish · new turns wait 8 min",
      act: "stop",
      on: rows,
    })
    // The drain over, it cut none: it waits on, and they can be stopped.
    const on = rowOf(held, now + 8 * MINUTE, 2)
    expect(on).toMatchObject({ status: "2 Agents", act: "stop" })
    expect(on.drains).toBeUndefined()
    // The engine waits for turns this window does not count too.
    expect(rowOf(held, now + 8 * MINUTE, 0)).toMatchObject({ act: "stop" })
    const done = with_(ready, {
      held: true,
      waits: { ...drains, turns: 0 },
    })
    expect(rowOf(done, now, 0).act).toBeUndefined()
  })

  it("Agents that never pause are the Person's to stop: the line asks, and the bar has its dot", () => {
    const gone = { ...waits, turns: 7, gave_up: true }
    const by = (more: Partial<UpdateState>) => {
      const machine = devbox({ said: said({ ...copy, ...more, waits: gone }) })
      return { machine, row: rowOf(machine, now) }
    }
    // By itself, and after the Person's Update.
    for (const stuck of [by({}), by({ held: true })]) {
      expect(stuck.row).toMatchObject({
        kind: "waits",
        status: "7 Agents",
        why: "Its Agents don't pause: stop them to update now. Updates by itself once 7 Agents finish.",
        act: "stop",
      })
      expect(headOf([stuck], ready, now)).toMatchObject({
        look: "waits",
        title: "dev.642 waits for 7 Agents",
        say: "They don't pause · stop them to update",
        act: "stop",
        asks: true,
      })
    }
    // A terminal holds it still once they are done.
    const open = devbox({
      said: said({ ...copy, waits: { ...gone, terminals: 1 } }),
    })
    expect(rowOf(open, now).why).toContain(
      "once 7 Agents finish and its terminal closes."
    )
    // Beside one that may yet pause, it stops those alone that do not.
    const machine = devbox({
      name: "arc",
      said: said({ ...copy, waits: { ...waits, turns: 1 } }),
    })
    const other = { machine, row: rowOf(machine, now) }
    expect(headOf([other], ready, now).asks).toBeUndefined()
    const stuck = by({})
    expect(headOf([other, stuck], ready, now)).toMatchObject({
      title: "dev.642 waits for 7 Agents on devbox",
      say: "They don't pause · stop them to update",
      on: [stuck],
    })
  })

  it("before the click the head says whom its Update would wait for", () => {
    const there = with_(ready, { with_app: true })
    const rows = [{ machine: there, row: rowOf(there, now, 1) }]
    expect(headOf(rows, ready, now)).toMatchObject({
      act: "update",
      say: "Updates once 1 Agent finishes",
    })
    // Beside an engine that goes on, the app waits for no one.
    const beside = with_(ready, { ...copy, waits: { ...waits, turns: 2 } })
    expect(
      headOf([{ machine: beside, row: rowOf(beside, now, 2) }], ready, now).say
    ).toBe("This window restarts now, the rest once 2 Agents finish")
    // The app alone restarts: none waits.
    expect(rowOf(with_(ready), now, 1).turns).toBeUndefined()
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

describe("the head: one line and one button over every machine", () => {
  const listed = (more: Partial<MachineUpdates>) => {
    const machine = devbox(more)
    return { machine, row: rowOf(machine, now, undefined, "0.1.0-dev.642") }
  }
  const asks = (name: string) =>
    listed({
      host: name,
      name,
      said: said({
        ready: "0.1.0-dev.642",
        takes: "ask",
        waits: { ...waits, person: true },
      }),
    })
  const waiting = listed({
    said: said({ ready: "0.1.0-dev.642", waits: { ...waits, turns: 2 } }),
  })
  const failing = listed({
    host: "m1pro",
    name: "m1pro",
    said: said({ failed: "no space left" }),
  })
  const ok = listed({
    said: said({ running: "0.1.0-dev.642", looked: now - 3 * MINUTE }),
  })
  const away = listed({
    host: "m1pro",
    name: "m1pro",
    away: true,
    said: said(),
  })

  it("one Update takes every machine that asks for it", () => {
    const [arc, mac] = [asks("arc"), asks("mac")]
    expect(headOf([arc, mac], app, now)).toMatchObject({
      look: "ready",
      title: "Banda Dev dev.642 is ready",
      say: "Updates both machines",
      act: "update",
      on: [arc, mac],
    })
    expect(headOf([arc, ok], app, now)).toMatchObject({
      say: "Updates arc",
      on: [arc],
    })
    // Opened to update one, it is that one's.
    expect(headOf([arc, mac], app, now, false, "mac")).toMatchObject({
      say: "Updates mac",
      on: [mac],
    })
  })

  it("one that failed keeps no Update from the others, and is said once they are done", () => {
    const arc = asks("arc")
    expect(headOf([arc, failing], app, now)).toMatchObject({
      act: "update",
      on: [arc],
    })
    expect(headOf([ok, waiting, failing], app, now)).toMatchObject({
      look: "failed",
      title: "Couldn't update m1pro",
      say: "Not enough disk space",
      details: "no space left",
      act: "retry",
      on: [failing],
    })
  })

  it("one that waits for Agents says for how many, and can stop them", () => {
    expect(headOf([ok, waiting], app, now)).toMatchObject({
      look: "waits",
      title: "dev.642 waits for 2 Agents",
      say: "Updates by itself once they finish",
      act: "stop",
      on: [waiting],
    })
  })

  it("one that waits for a terminal alone offers no Update: it goes by itself", () => {
    const terminal = listed({
      said: said({
        ready: "0.1.0-dev.642",
        waits: { ...waits, terminals: 1 },
      }),
    })
    expect(headOf([terminal], app, now)).toMatchObject({
      say: "Updates by itself once its terminal closes",
      act: "check",
    })
  })

  it("a command of brew's keeps no button from the other machines", () => {
    const out: AppUpdate = { ...ready, phase: "out", command: "brew upgrade" }
    const here = listed({ host: undefined, said: said({ app: out }) })
    expect(headOf([here, waiting], out, now)).toMatchObject({ act: "stop" })
    expect(headOf([here, failing], out, now)).toMatchObject({ act: "retry" })
    expect(headOf([here, ok], out, now)).toMatchObject({
      act: "copy",
      command: "brew upgrade",
    })
  })

  it("a terminal that closes with the Agents is said", () => {
    const both = listed({
      said: said({
        ready: "0.1.0-dev.642",
        waits: { ...waits, turns: 1, terminals: 1 },
      }),
    })
    expect(headOf([both], app, now)).toMatchObject({
      say: "Updates by itself once it finishes and a terminal closes",
      act: "stop",
    })
    expect(terminalsOf([both])).toBe(1)
    // The Person's own Update waits for no terminal, and still closes it.
    const held = listed({ said: { ...both.machine.said!, held: true } })
    expect(headOf([held], app, now).say).toBe(
      "Updates by itself once it finishes"
    )
    expect(terminalsOf([held])).toBe(1)
  })

  it("one that has just started on the newest another found is up to date", () => {
    const started = listed({
      host: "arc",
      name: "arc",
      said: { running: "0.1.0-dev.642" },
    })
    expect(started.row.kind).toBe("ok")
    expect(headOf([ok, started], app, now)).toMatchObject({
      look: "ok",
      say: "dev.642",
    })
  })

  it("a download says how far it is, with no button", () => {
    const taking = listed({
      said: said({
        taking: { version: "0.1.0-dev.642", share: 0.5, size: 68_000_000 },
      }),
    })
    const head = headOf([ok, taking], app, now)
    expect(head).toEqual({
      look: "downloading",
      title: "Downloading dev.642",
      say: "34 of 68 MB",
      share: 0.5,
      on: [],
    })
    expect(hoverHead(head)).toBe("Downloading dev.642 · 50%")
  })

  it("all up to date says the version and when they looked, or who is away", () => {
    expect(headOf([ok], app, now)).toEqual({
      look: "ok",
      title: "Banda Dev is up to date",
      say: "dev.642 · checked 3m ago",
      act: "check",
      on: [],
    })
    expect(headOf([ok, away], app, now)).toMatchObject({
      look: "ok",
      say: "dev.642 · m1pro is away",
    })
    expect(headOf([ok], app, now, true)).toEqual({
      look: "looking",
      title: "Checking for updates…",
      on: [],
    })
  })

  it("the bar shows it with nothing to say only where the app updates itself", () => {
    const head = headOf([ok], app, now)
    const once = { ...app, always: undefined }
    expect(shownOn(head, app)).toBe(true)
    expect(shownOn(head, once)).toBe(false)
    expect(shownOn(headOf([failing], app, now), once)).toBe(true)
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

describe("a version is said by its number and its day (ADR 0141, decision 1)", () => {
  // The mock's day: 1763 is out today, after 1751.
  const today = Date.UTC(2026, 11, 1, 9, 0)
  const notes = { day: "2026-12-01" }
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

  it("a machine behind is named with what it runs, and its days are in its hover", () => {
    const machines = [mac, on("devbox", "0.1763.0", "2026-12-01")]
    const rows = rowsOf(machines)
    const knows = knownOf(app, machines, today)
    expect(headOf(rows, app, today)).toMatchObject({
      look: "quiet",
      title: "Banda Dev 1763 is out",
      say: "mac runs 1751",
      act: "check",
    })
    expect(rows[0]!.row).toMatchObject({ status: "1751", why: "1763 is out." })
    expect(hoverOf(rows[0]!.row, knows)).toBe("1751 · 28 Nov")
    expect(hoverOf(rowsOf([arc])[0]!.row, knows)).toBe(
      "1751 · 28 Nov → 1763 · today"
    )
  })

  it("a machine alone says which day its version came out", () => {
    expect(headOf(rowsOf([arc]), app, today)).toMatchObject({
      title: "Banda Dev 1763 is ready",
      say: "Out today",
    })
    const silent = { ...arc, said: { ...arc.said!, notes: undefined } }
    expect(headOf(rowsOf([silent]), app, today).say).toBeUndefined()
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
      expect(hoverOf(row, knownOf(local, [here], today))).toBeUndefined()
      expect(headOf([{ machine: here, row }], local, today)).toMatchObject({
        look: "quiet",
        title: "Banda Local's updates are off",
        say: "A checkout's build never updates itself",
      })
    }
  })
})
