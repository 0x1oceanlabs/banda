import { expect, test } from "vitest"
import { HERE, type HostState, shownOf } from "@banda/core"
import {
  awayShort,
  buildWords,
  factsWords,
  footWords,
  standingOf,
  routeWords,
  otherBanda,
  stateWords,
  unfitSaid,
  unfitShort,
  unfitTip,
  whereWhy,
  whereWords,
  whyWords,
} from "./words"

const live = (version: string | null, build = "abc1234ff"): HostState => ({
  name: "arc",
  ssh: "arc",
  state: "live",
  build,
  version,
  own: { build: "abc1234ff", version: "0.1.0-dev.421" },
})

test("a machine's state, in Settings' words", () => {
  expect(stateWords(live("0.1.0-dev.421"))).toBe("live · same build")
  expect(stateWords(live("0.1.0-dev.418", "def"))).toBe("live · other build")
  // The same release on another system, whose build has an id of its own.
  expect(stateWords(live("0.1.0-dev.421", "def"))).toBe("live · same build")
  // A browser whose page was built by hand knows none of its own (#3919).
  const browser = {
    ...live("0.1791.0"),
    own: { build: null, version: null },
  } as HostState
  expect(stateWords(browser)).toBe("live")
  expect(buildWords(browser)).toBe("1791")
  // Only the slower road is named on the row.
  const by = (route: "tailnet" | "relay" | "ssh") =>
    ({ ...live("0.1.0-dev.421"), route }) as HostState
  expect(stateWords(by("tailnet"))).toBe("live · same build")
  expect(stateWords(by("ssh"))).toBe("live · same build · via ssh")
  expect(stateWords(by("relay"))).toBe("live · same build · via relay")
  expect(routeWords(by("relay"), "arc", 61)).toEqual({
    road: "relay · 61 ms",
    about:
      "Through its relay, by its host key: arc's door on the tailnet does not answer.",
  })
  expect(routeWords(by("tailnet"), "arc", 18.4)).toEqual({
    road: "tailnet · 18 ms",
    about: "At arc's door on the tailnet.",
  })
  expect(routeWords(by("ssh"), "arc")).toEqual({
    road: "ssh",
    about: "Through an ssh forward: arc's door on the tailnet does not answer.",
  })
  expect(routeWords(live("0.1.0-dev.421"), "arc", 18)).toBeUndefined()
  expect(stateWords({ name: "arc", ssh: "arc", state: "connecting" })).toBe(
    "connecting"
  )
  expect(
    stateWords({ name: "arc", ssh: "arc", state: "signin", url: "https://x" })
  ).toBe("sign in to Tailscale")
  expect(
    stateWords({ name: "arc", ssh: "arc", state: "away", why: "ssh ended" })
  ).toBe("away")
  expect(stateWords({ name: "arc", ssh: "arc", state: "stopped" })).toBe(
    "stopped"
  )
  expect(
    stateWords({ name: "arc", ssh: "arc", state: "refused", why: "no banda" })
  ).toBe("refused")
})

test("a live machine's build says whether it is this window's; none is known while it is not live", () => {
  expect(buildWords(live("0.1.0-dev.421"))).toBe("dev.421, same as here")
  expect(buildWords(live("0.1.0-dev.418", "def"))).toBe("dev.418 vs dev.421")
  // One that says no version is told by its build.
  expect(buildWords(live(null, "abc1234ff"))).toBe("abc1234 vs dev.421")
  expect(
    buildWords({ name: "arc", ssh: "arc", state: "stopped" })
  ).toBeUndefined()
})

test("what a machine says it is shows on one line, each part cleaned, a part it leaves out left out", () => {
  expect(factsWords(["SLIMBOOK EVO14", "Arch Linux"])).toBe(
    "SLIMBOOK EVO14 · Arch Linux"
  )
  expect(factsWords([undefined, "macOS 26.1"])).toBe("macOS 26.1")
  expect(factsWords(["\u200b", null])).toBe("")
  expect(factsWords(["x".repeat(60)])).toHaveLength(40)
})

const MINUTE = 60_000
const arc = { name: "arc", ssh: "arc" }

test("how long a machine is out of reach, by a card's short steps: away in its first minute; stopped says so", () => {
  const now = 10 * 60 * MINUTE
  expect(awayShort({ since: now - 5_000 }, now)).toBe("away")
  expect(awayShort({ since: now - 40_000 }, now)).toBe("away")
  expect(awayShort({ since: now - MINUTE }, now)).toBe("away 1m")
  expect(awayShort({ since: now - 12 * MINUTE }, now)).toBe("away 12m")
  expect(awayShort({ since: now - 3 * 60 * MINUTE, stopped: true }, now)).toBe(
    "stopped 3h"
  )
})

test("the foot's words and dot for a machine, by how the Window shows it (ADR 0098, decision 18)", () => {
  const now = 10 * 60 * MINUTE
  const seen = shownOf(undefined, live("0.1.0-dev.421"), 0)
  expect([footWords(seen, now), standingOf(seen.state)]).toEqual([
    "live",
    "live",
  ])
  expect(footWords(shownOf(seen, live("0.1.0-dev.418", "def"), 0), now)).toBe(
    "other build"
  )
  // Away since it was last heard, as its cards count it.
  const away = shownOf(
    seen,
    { ...arc, state: "away", why: "ssh ended" },
    now - 20 * MINUTE,
    undefined,
    now - 12 * MINUTE
  )
  expect([footWords(away, now), standingOf(away.state)]).toEqual([
    "away 12m",
    "away",
  ])
  const stopped = shownOf(seen, { ...arc, state: "stopped" }, now - MINUTE)
  expect(footWords(stopped, now)).toBe("stopped 1m")
  // Reaching it again after it was away, it is still out of reach.
  const back = shownOf(away, { ...arc, state: "connecting" }, now)
  expect([footWords(back, now), standingOf(back.state)]).toEqual([
    "away 12m",
    "away",
  ])
  const signin = shownOf(
    undefined,
    { ...arc, state: "signin", url: "https://x" },
    now
  )
  expect([footWords(signin, now), standingOf(signin.state)]).toEqual([
    "sign in to Tailscale",
    "asks",
  ])
  const refused = shownOf(
    undefined,
    { ...arc, state: "refused", why: "no banda" },
    now
  )
  expect([footWords(refused, now), standingOf(refused.state)]).toEqual([
    "refused",
    "refused",
  ])
})

test("a machine whose Banda this window cannot read: which is older, and which to update (#2026)", () => {
  const at = (version: string | null, own: string | null, build = "def") => ({
    build,
    version,
    own: { build: "abc1234ff", version: own },
  })
  const older = at("0.1784.0", "0.1791.0")
  expect(unfitShort(older)).toBe("older Banda")
  expect(unfitSaid(older, "devbox")).toEqual({
    title: "Update Banda on devbox",
    why: "devbox runs Banda 1784, older than this window's.",
  })
  const newer = at("0.1791.0", "0.1784.0")
  expect(unfitShort(newer)).toBe("newer Banda")
  expect(unfitSaid(newer, "devbox")).toEqual({
    title: "Update this Banda",
    why: "devbox runs Banda 1791, newer than this window's.",
  })
  expect(unfitTip(newer, "devbox")).toBe(
    "Update this Banda. devbox runs Banda 1791, newer than this window's."
  )
  const ours = {
    title: "devbox's Banda said something this window cannot read",
    why: "What broke is in Settings → Problems.",
  }
  // One release for two systems is one Banda: what broke is ours (#2033),
  // and the card blames no Banda for it (#3916).
  const same = at("0.1791.0", "0.1791.0", "def5678aa")
  expect(unfitSaid(same, "devbox")).toEqual(ours)
  expect(otherBanda(same)).toBeUndefined()
  expect(unfitShort(same)).toBe("not checked yet")
  expect(otherBanda(older)).toBe("1784 vs 1791")
  // A page built by hand knows none of its own, so it blames none.
  const browser = {
    build: "def5678aa",
    version: "0.1791.0",
    own: { build: null, version: null },
  }
  expect(otherBanda(browser)).toBeUndefined()
  expect(unfitShort(browser)).toBe("not checked yet")
  expect(unfitSaid(browser, "devbox")).toEqual(ours)
  // Two checkouts of one version: neither is older, both are named.
  const other = at("0.1.0", "0.1.0", "def5678aa")
  expect(unfitShort(other)).toBe("other Banda")
  expect(unfitSaid(other, "devbox")).toEqual({
    ...ours,
    why: "def5678 vs abc1234: put both on one build.",
  })
  // Nothing known of it: where to look.
  expect(unfitSaid(undefined, "devbox")).toEqual(ours)
})

test("where a Task works: how its machine stands, and why it is out of reach (#5779)", () => {
  const at = (state: HostState) => ({
    ...shownOf(undefined, state, 0),
    named: { name: "devbox", icon: "server" as const },
  })
  const away = at({ name: "arc", ssh: "arc", state: "away", why: "ssh ended" })
  expect(whereWords(at(live("0.1.0-dev.421")))).toBe("live")
  expect(whereWhy(at(live("0.1.0-dev.421")))).toBeUndefined()
  expect(whereWords(at(live("0.1.0-dev.418", "def")))).toBe("other build")
  expect(whereWords(away, "40 min")).toBe("away · 40 min")
  // Never heard, or within its first minute, it says no time.
  expect(whereWords(away)).toBe("away")
  // The card says it once, by how it stands.
  expect(whereWhy(away)).toBeUndefined()
  const stopped = at({ name: "arc", ssh: "arc", state: "stopped" })
  expect(whereWords(stopped)).toBe("stopped")
  expect(whereWhy(stopped)).toBeUndefined()
  const refused = at({
    ...{ name: "arc", ssh: "arc" },
    state: "refused",
    why: "an older window",
  })
  expect(whereWhy(refused)).toBe("an older window")
  // This machine, its engine up and as it restarts.
  const here = { name: HERE, ssh: "" }
  const none = { build: null, version: null }
  expect(whereWords(at({ ...here, state: "live", ...none, own: none }))).toBe(
    "this machine"
  )
  const back = at({ ...here, state: "away", why: "Banda is restarting" })
  expect(whereWhy(back)).toBe("Banda is restarting")
})

test("why a machine is away is one sentence of it, with no road in it", () => {
  for (const why of [
    "it stopped answering through ssh: it answered no ping twice",
    "its door on the tailnet stopped answering: it closed the session",
  ])
    expect(whyWords("arc", why)).toBe("arc stopped answering.")
  expect(whyWords("arc", "it refused this device")).toBe(
    "arc refused this device"
  )
  expect(whyWords("arc", "ssh could not reach arc")).toBe(
    "ssh could not reach arc"
  )
  expect(whyWords("mac", "This device was removed from this machine.")).toBe(
    "mac: This device was removed from this machine."
  )
  const door = "its door on the tailnet, https://arc.ts.net, took too long"
  expect(whyWords("arc", door)).toBe(`arc: ${door}`)
  expect(whyWords("arc", "Tailscale is off here")).toBe(
    "arc: Tailscale is off here"
  )
})
