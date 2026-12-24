import { type Engine, Refused } from "@banda/contract"
import type { PairedDevice } from "@banda/contract/network"
import { expect, test, vi } from "vitest"
import { missedWords, pairedWords, remove } from "./paired"

const PHONE: PairedDevice = {
  id: "on-arc" as PairedDevice["id"],
  name: "iPhone",
  kind: "phone",
  key: "phone-key",
  origin: "https://arc.example.ts.net",
  here: false,
  added_at: 1_000,
}

/** A machine that paired `devices`, and what it was asked. */
function machine(devices: PairedDevice[] | "away") {
  const command = vi.fn(async () => null)
  const call = vi.fn(async () => {
    if (devices === "away") throw new Error("away")
    return { host_key: "host", devices }
  })
  return { command, it: { command, call } as unknown as Engine }
}

test("a device removed from every machine is found on each by its key, and a machine that does not answer is named", async () => {
  const arc = machine([PHONE])
  const devbox = machine([
    { ...PHONE, id: "on-devbox" as PairedDevice["id"] },
    { ...PHONE, id: "other" as PairedDevice["id"], key: "other-key" },
  ])
  const mac = machine([])
  const laptop = machine("away")
  const done = await remove(arc.it, PHONE, [
    { engine: devbox.it, name: "devbox" },
    { engine: mac.it, name: "this Mac" },
    { engine: laptop.it, name: "laptop" },
  ])
  expect(arc.command.mock.calls).toEqual([
    ["network.remove", { device: "on-arc" }],
  ])
  expect(devbox.command.mock.calls).toEqual([
    ["network.remove", { device: "on-devbox" }],
  ])
  // It never paired there: nothing to remove, and nothing missed.
  expect(mac.command).not.toHaveBeenCalled()
  expect(done).toEqual({ missed: [{ name: "laptop" }] })
  // Only from one: no other machine is asked.
  expect(await remove(arc.it, PHONE)).toEqual({ missed: [] })
})

test("a machine that has the device and refuses to remove it is told by its words, apart from one that gave no answer (#4278)", async () => {
  /** A machine that has the phone, and fails its removal so. */
  const fails = (...[refusal, how]: ConstructorParameters<typeof Refused>) => {
    const one = machine([PHONE])
    one.command.mockRejectedValue(new Refused(refusal, how))
    return one.it
  }
  const others = {
    team: fails({ code: "forbidden", message: "Only the owner." }),
    // Removed between the two calls, as by the network's log.
    mac: fails({ code: "not_found", message: "No such device." }),
    // Its engine went as it was asked: it may have been done.
    studio: fails({ code: "may_have_run", message: "It may have been done." }),
    // Its door refused the connection: it was not asked.
    laptop: fails(
      { code: "forbidden", message: "Not let in." },
      { unsent: true }
    ),
  }
  const { missed } = await remove(
    machine([PHONE]).it,
    PHONE,
    Object.entries(others).map(([name, engine]) => ({ name, engine }))
  )
  expect(missed).toEqual([
    { name: "team", refused: "Only the owner." },
    { name: "studio" },
    { name: "laptop" },
  ])
  expect(missedWords("iPhone", missed)).toEqual({
    title: "iPhone still reaches team, studio and laptop",
    description:
      "team: Only the owner.\nRemove it from studio and laptop once this window reaches them.",
  })
  // Two that refused: each its own reason, by its name.
  const mac = { name: "mac", refused: "Only an admin." }
  expect(missedWords("iPhone", [missed[0]!, mac])).toEqual({
    title: "iPhone still reaches team and mac",
    description: "team: Only the owner.\nmac: Only an admin.",
  })
  expect(missedWords("iPhone", missed.slice(0, 1))).toEqual({
    title: "iPhone still reaches team",
    description: "Only the owner.",
  })
  expect(missedWords("iPhone", missed.slice(2))).toEqual({
    title: "iPhone still reaches laptop",
    description: "Remove it there once this window reaches it.",
  })
})

test("a row says a device's kind, when it was added and where its page came from", () => {
  expect(pairedWords(PHONE, 7_201_000)).toBe(
    "Phone · added 2h ago · from arc.example.ts.net"
  )
  expect(pairedWords(PHONE, 1_500)).toBe(
    "Phone · added now · from arc.example.ts.net"
  )
  expect(
    pairedWords({ ...PHONE, kind: "cli", origin: undefined }, 61_000)
  ).toBe("CLI · added 1m ago")
  // One that came in by an invitation was let in by nobody's Allow: it
  // says so, and whose invitation, where the list has that device.
  expect(pairedWords({ ...PHONE, invited: true }, 7_201_000, "M1PRO")).toBe(
    "Phone · invited 2h ago by M1PRO · from arc.example.ts.net"
  )
  expect(pairedWords({ ...PHONE, invited: true }, 1_500)).toBe(
    "Phone · invited now · from arc.example.ts.net"
  )
  expect(pairedWords(PHONE, 7_201_000, "M1PRO")).toBe(
    "Phone · added 2h ago · from arc.example.ts.net"
  )
  // The device the Person reads it on, as the machine says it.
  expect(pairedWords(PHONE, 7_201_000, undefined, PHONE.id)).toBe(
    "Phone · this device · added 2h ago · from arc.example.ts.net"
  )
  expect(pairedWords({ ...PHONE, kind: "desktop", here: true }, 61_000)).toBe(
    "Desktop · this machine's window"
  )
})
