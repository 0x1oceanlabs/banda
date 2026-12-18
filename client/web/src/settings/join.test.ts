import { expect, test, vi } from "vitest"
import { doorIn } from "@banda/contract"
import { join, KeyRefused } from "./join"

// A relay that refuses this device, as main says it.
vi.mock("../boot", () => ({
  device: {
    hosts: {
      door: () =>
        Promise.resolve({
          refused: "relay.banda.so refuses this device",
          key: "ab".repeat(32),
        }),
    },
  },
}))

const KEY = "h".repeat(43)
const SECRET = "s".repeat(43)

test("what the Person gave is a door only as an address with no path, and its link's fragment is an invitation or the link is cut (ADR 0152, decision 3)", () => {
  // An ssh address, a name and a path are no door: Connect goes by ssh.
  for (const text of ["arc", "roma@arc", "ssh://roma@arc", "", "https://"])
    expect(doorIn(text)).toBeUndefined()
  expect(doorIn("https://arc.tail1234.ts.net/settings")).toBeUndefined()
  expect(doorIn("https://arc.tail1234.ts.net/?x=1")).toBeUndefined()
  // A door, as it is written and as a browser's address bar has it.
  for (const text of [
    "https://arc.tail1234.ts.net",
    " https://arc.tail1234.ts.net/ ",
    "HTTPS://ARC.tail1234.ts.net/#",
  ])
    expect(doorIn(text)).toEqual({ door: "https://arc.tail1234.ts.net" })
  expect(doorIn("https://arc.tail1234.ts.net:8443")).toEqual({
    door: "https://arc.tail1234.ts.net:8443",
  })
  // An invitation: the host key and the secret, as `network.invite`
  // writes them.
  expect(doorIn(`https://arc.tail1234.ts.net/#${KEY}.${SECRET}`)).toEqual({
    door: "https://arc.tail1234.ts.net",
    invited: { hostKey: KEY, secret: SECRET },
  })
  // Cut short on its way, it is no door to ask at with a code instead.
  for (const hash of [`${KEY}.${SECRET.slice(0, 20)}`, KEY, "go/thread"])
    expect(doorIn(`https://arc.tail1234.ts.net/#${hash}`)).toBe("cut")
})

test("a relay that refuses this device ends the asking in its words, with this device's key to send for its list (ADR 0177, decision 6)", async () => {
  const said: unknown[] = []
  const { done } = join(
    {
      door: "https://relay.banda.so",
      invited: { hostKey: KEY, secret: SECRET },
    },
    (joining) => said.push(joining)
  )
  const refused = await done.catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(KeyRefused)
  expect(refused).toMatchObject({
    message: "relay.banda.so refuses this device",
    key: "ab".repeat(32),
    relay: "relay.banda.so",
  })
  // Nothing was asked anywhere.
  expect(said).toEqual([])
})
