// @vitest-environment happy-dom
/**
 * Invite a device (ADR 0152, decision 3): the machine makes the
 * invitation, the window shows it as a QR code and a link, and once the
 * device it lets in came, lets it in on the other machines it reaches.
 */
import { type Engine, Refused } from "@banda/contract"
import type { Invitation, PairedDevice, Used } from "@banda/contract/network"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { encode } from "uqr"
import { afterEach, expect, test, vi } from "vitest"

const toasts: string[] = []
vi.mock("@banda/ui/components/sonner", () => ({
  toast: (said: string) => toasts.push(said),
}))

const { InviteDialog } = await import("./InviteDialog")
const { QrCode } = await import("./QrCode")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => {
  vi.useRealTimers()
  document.body.replaceChildren()
  toasts.length = 0
})

const LINK = `https://arc.example.ts.net/#${"h".repeat(43)}.${"s".repeat(43)}`

const MAC: PairedDevice = {
  id: "mac" as PairedDevice["id"],
  name: "M1PRO",
  kind: "desktop",
  key: "mac-key",
  origin: "app://banda",
  here: false,
  added_at: 1,
}

const PHONE: PairedDevice = {
  id: "phone" as PairedDevice["id"],
  name: "Roma's iPhone",
  kind: "phone",
  key: "phone-key",
  origin: "https://arc.example.ts.net",
  here: false,
  added_at: 2,
  added_by: MAC.id,
  invited: true,
}

/** A machine whose devices are `devices` now, and what it was asked. */
function machine(devices: PairedDevice[], invite?: Invitation | Refused) {
  const invited: Used[] = []
  const command = vi.fn(async (method: string, params: object) => {
    if (method === "network.invite") {
      if (invite instanceof Refused) throw invite
      return invite
    }
    if (method === "network.add")
      return { ...PHONE, id: `there-${devices.length}`, ...params }
    return null
  })
  const call = vi.fn(async () => ({
    host_key: "host",
    devices: [...devices],
    invited: [...invited],
    doors: ["https://there.example.ts.net"],
  }))
  return {
    devices,
    invited,
    command,
    call,
    engine: { command, call } as unknown as Engine,
  }
}

async function shown(node: React.ReactNode) {
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  await act(() => root.render(node))
  return root
}

const tick = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

test("an invitation shows as a QR code and its link; the device it lets in joins every machine the window reaches, and the window says so once", async () => {
  vi.useFakeTimers({
    toFake: [
      "setInterval",
      "clearInterval",
      "setTimeout",
      "clearTimeout",
      "Date",
    ],
  })
  const invitation: Invitation = {
    secret: "s".repeat(43),
    host_key: "h".repeat(43),
    id: "this-one",
    until: Date.now() + 5 * 60_000,
    links: [LINK],
    by: MAC.id,
  }
  // A device an earlier invitation of this window's let in is there
  // already, and the machine says by which: not this one's.
  const before: PairedDevice = {
    ...PHONE,
    id: "watch" as PairedDevice["id"],
    name: "Watch",
  }
  const arc = machine([MAC, before], invitation)
  arc.invited.push({ invitation: "an-earlier-one", device: before.id })
  const devbox = machine([])
  const closed = vi.fn()
  await shown(
    <InviteDialog
      at={{ engine: arc.engine, name: "arc" }}
      others={[{ engine: devbox.engine, name: "devbox" }]}
      onClose={closed}
    />
  )
  await tick(0)
  const dialog = document.querySelector("[data-invite]")!
  expect(dialog.getAttribute("data-invite")).toBe("made")
  expect(dialog.textContent).toContain(LINK)
  expect(dialog.querySelector('[role="img"]')?.getAttribute("aria-label")).toBe(
    "An invitation to arc, as a QR code"
  )
  expect(dialog.textContent).toContain("not used yet")
  // Nobody came yet: nothing else is asked of any machine.
  await tick(4000)
  expect(devbox.command).not.toHaveBeenCalled()

  // Another invitation lets a device in meanwhile: not this one's.
  arc.devices.push({
    ...PHONE,
    id: "tablet" as PairedDevice["id"],
    name: "Tablet",
    added_by: "someone-else" as PairedDevice["id"],
  })
  await tick(2000)
  expect(dialog.getAttribute("data-invite")).toBe("made")
  // The phone opens it: arc lists it, and says this invitation let it in.
  arc.devices.push(PHONE)
  arc.invited.push({ invitation: "this-one", device: PHONE.id })
  await tick(2000)
  expect(dialog.getAttribute("data-invite")).toBe("joined")
  expect(dialog.textContent).toContain("Roma's iPhone joined arc and devbox.")
  // Paired on devbox by the key it proved at arc, and each handed the other.
  expect(devbox.command.mock.calls[0]).toEqual([
    "network.add",
    {
      key: "phone-key",
      name: "Roma's iPhone",
      kind: "phone",
      origin: "https://arc.example.ts.net",
    },
  ])
  expect(arc.command.mock.calls.map(([method]) => method)).toEqual([
    "network.invite",
    "network.hand",
  ])
  // Once, however often the dialog looks after.
  await tick(6000)
  expect(devbox.command.mock.calls.map(([method]) => method)).toEqual([
    "network.add",
    "network.hand",
  ])
  expect(toasts).toEqual(["Roma's iPhone joined arc and devbox"])
  // It looks no more once it is let in.
  const asked = arc.call.mock.calls.length
  await tick(10_000)
  expect(arc.call.mock.calls.length).toBe(asked)
})

test("a machine whose door is served nowhere says why it makes no invitation, and one past its time is made anew", async () => {
  const nowhere = machine(
    [],
    new Refused({
      code: "conflict",
      message: "Nothing serves this machine's door beyond the machine itself.",
    })
  )
  await shown(
    <InviteDialog
      at={{ engine: nowhere.engine, name: "arc" }}
      others={[]}
      onClose={() => {}}
    />
  )
  await act(async () => {})
  const alert = document.querySelector('[role="alert"]')
  expect(alert?.textContent).toContain("Nothing serves this machine's door")
  // It may be asked again, as a full machine may have room later.
  const retry = [...document.querySelectorAll("button")].find(
    (one) => one.textContent === "Try again"
  )!
  await act(async () => retry.click())
  expect(nowhere.command.mock.calls).toHaveLength(2)
  document.body.replaceChildren()

  vi.useFakeTimers({
    toFake: [
      "setInterval",
      "clearInterval",
      "setTimeout",
      "clearTimeout",
      "Date",
    ],
  })
  // From an engine before it said which device an invitation let in.
  const soon: Invitation = {
    secret: "s".repeat(43),
    host_key: "h".repeat(43),
    until: Date.now() + 1500,
    links: [LINK],
    by: MAC.id,
  }
  const arc = machine([], soon)
  await shown(
    <InviteDialog
      at={{ engine: arc.engine, name: "arc" }}
      others={[]}
      onClose={() => {}}
    />
  )
  await tick(0)
  await tick(2000)
  expect(document.body.textContent).toContain("Its time ran out.")
  // A device that came at its last moment is still let in: it looks on.
  const looked = arc.call.mock.calls.length
  await tick(4000)
  expect(arc.call.mock.calls.length).toBeGreaterThan(looked)
  const again = [...document.querySelectorAll("button")].find(
    (one) => one.textContent === "Make a new one"
  )!
  await act(async () => again.click())
  await tick(0)
  expect(
    arc.command.mock.calls.filter(([method]) => method === "network.invite")
  ).toHaveLength(2)
  // Such an engine names no device: the one this window's device
  // invited is it, as before.
  arc.devices.push(PHONE)
  await tick(2000)
  expect(document.body.textContent).toContain("Roma's iPhone joined arc.")
})

test("a QR code draws each dark module of the link's code once, inside a margin of four", async () => {
  await shown(<QrCode text={LINK} label="code" />)
  const svg = document.querySelector("svg")!
  const { data, size } = encode(LINK, { ecc: "M", border: 4 })
  expect(svg.getAttribute("viewBox")).toBe(`0 0 ${size} ${size}`)
  const squares = svg.querySelector("path")!.getAttribute("d")!.match(/M/g)!
  expect(squares).toHaveLength(data.flat().filter(Boolean).length)
  // The margin is light: no square starts in it.
  const starts = [
    ...svg
      .querySelector("path")!
      .getAttribute("d")!
      .matchAll(/M(\d+) (\d+)/g),
  ].map(([, x, y]) => [Number(x), Number(y)])
  expect(
    starts.every(
      ([x, y]) => x! >= 4 && y! >= 4 && x! < size - 4 && y! < size - 4
    )
  ).toBe(true)
})

test("an invitation through a relay says where to paste its link, as a browser opens nothing there yet (ADR 0177, decision 5)", async () => {
  const link = `https://relay.banda.so/#${"h".repeat(43)}.${"s".repeat(43)}`
  const invitation: Invitation = {
    secret: "s".repeat(43),
    host_key: "h".repeat(43),
    id: "through-relay",
    until: Date.now() + 5 * 60_000,
    links: [link],
    by: MAC.id,
  }
  const arc = machine([MAC], invitation)
  await shown(
    <InviteDialog
      at={{ engine: arc.engine, name: "arc" }}
      others={[]}
      relay="https://relay.banda.so"
      onClose={() => {}}
    />
  )
  await act(async () => {})
  const dialog = document.querySelector("[data-invite]")!
  expect(dialog.textContent).toContain(link)
  expect(dialog.textContent).toContain(
    "Paste the link in Banda on the device: Settings → Machines → Add a machine."
  )
})

test("an invitation through a relay of a machine that serves a door on the tailnet: its code carries that door for a phone there, its link stays the relay's (#2569)", async () => {
  const relayLink = `https://relay.banda.so/#${"h".repeat(43)}.${"s".repeat(43)}`
  const invitation: Invitation = {
    secret: "s".repeat(43),
    host_key: "h".repeat(43),
    id: "both",
    until: Date.now() + 5 * 60_000,
    links: [relayLink, LINK],
    by: MAC.id,
  }
  const arc = machine([MAC], invitation)
  await shown(
    <InviteDialog
      at={{ engine: arc.engine, name: "arc" }}
      others={[]}
      relay="https://relay.banda.so"
      onClose={() => {}}
    />
  )
  await act(async () => {})
  const dialog = document.querySelector("[data-invite]")!
  expect(dialog.textContent).toContain(relayLink)
  expect(dialog.textContent).not.toContain(LINK)
  expect(dialog.textContent).toContain(
    "The code is for a phone on your tailnet."
  )
  const drawn = dialog.querySelector("svg path")!.getAttribute("d")
  const host = document.createElement("div")
  document.body.append(host)
  await act(async () =>
    createRoot(host).render(<QrCode text={LINK} label="code" />)
  )
  expect(host.querySelector("svg path")!.getAttribute("d")).toBe(drawn)
})
