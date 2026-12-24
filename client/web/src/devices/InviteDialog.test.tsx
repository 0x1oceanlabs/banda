// @vitest-environment happy-dom
/**
 * Invite a device (ADR 0152, decision 3): the machine makes the
 * invitation, the window shows it as a QR code and a link, and once the
 * device it lets in came, lets it in on the other machines it reaches.
 */
import { type Engine, Refused } from "@banda/contract"
import type {
  Invitation,
  Link,
  PairedDevice,
  Used,
} from "@banda/contract/network"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { encode } from "uqr"
import { afterEach, expect, test, vi } from "vitest"

const toasts: string[] = []
vi.mock("@banda/ui/components/sonner", () => ({
  toast: (said: string) => toasts.push(said),
}))

const { InviteDialog } = await import("./InviteDialog")
const { QrCode } = await import("./QrCode")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

/** What a test drew: unmounted after it, as what is left of one would run
 * with the test's page gone (#4030). */
const roots: Root[] = []

const clear = async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
}

afterEach(async () => {
  await clear()
  vi.useRealTimers()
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

/** An invitation as the dialog holds it: what `network.invite` answers,
 * and the secret and links `network.invitation` reads by its id. */
type Made = Invitation & Link

/** A machine whose devices are `devices` now, and what it was asked. */
function machine(devices: PairedDevice[], invite?: Made | Refused) {
  const invited: Used[] = []
  const command = vi.fn(async (method: string, params: object) => {
    if (method === "network.invite") {
      if (invite instanceof Refused) throw invite
      // Its answer keeps no secret, as its receipt keeps it (#3115); an
      // engine from before it said an id said it there.
      if (invite?.id === undefined) return invite
      const { host_key, id, until, by } = invite
      return { host_key, id, until, by }
    }
    if (method === "network.add")
      return { ...PHONE, id: `there-${devices.length}`, ...params }
    return null
  })
  const call = vi.fn(async (method: string, params?: { id: string }) => {
    // The secret and its links, read by the invitation's id.
    if (method === "network.invitation") {
      if (!invite || invite instanceof Refused || params?.id !== invite.id)
        throw new Refused({ code: "not_found", message: "No invitation." })
      const { secret, links, relay_link, relay_refuses, relay_silent } = invite
      return { secret, links, relay_link, relay_refuses, relay_silent }
    }
    return {
      host_key: "host",
      devices: [...devices],
      invited: [...invited],
      doors: ["https://there.example.ts.net"],
    }
  })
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
  roots.push(root)
  await act(() => root.render(node))
  return root
}

/** An invitation of the Mac's to arc, good for five minutes. */
const madeWith = (link: Omit<Link, "secret">): Made => ({
  secret: "s".repeat(43),
  host_key: "h".repeat(43),
  id: "invited",
  until: Date.now() + 5 * 60_000,
  by: MAC.id,
  ...link,
})

/** The dialog of a device's invitation to arc, whose links are those of
 * `link`, as a window that knows `relay` for arc's draws it. */
async function invited(
  link: Omit<Link, "secret">,
  relay: string | undefined,
  own = false
) {
  const arc = machine([MAC], madeWith(link))
  await shown(
    <InviteDialog
      at={{ engine: arc.engine, name: "arc" }}
      others={[]}
      relay={relay}
      own={own}
      onClose={() => {}}
    />
  )
  await act(async () => {})
  return [...document.querySelectorAll("[data-invite]")].at(-1)!
}

/** The code of `text` as it is drawn, by itself. */
async function codeOf(text: string) {
  await shown(
    <div data-alone>
      <QrCode text={text} label="code" />
    </div>
  )
  return [...document.querySelectorAll("[data-alone] svg path")]
    .at(-1)!
    .getAttribute("d")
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
  const invitation: Made = {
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
      again: true,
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

test("who is no admin looks for their device among their own, and never asks for every one (#4060)", async () => {
  vi.useFakeTimers({
    toFake: [
      "setInterval",
      "clearInterval",
      "setTimeout",
      "clearTimeout",
      "Date",
    ],
  })
  const team = machine([], {
    secret: "s".repeat(43),
    host_key: "h".repeat(43),
    id: "this-one",
    until: Date.now() + 5 * 60_000,
    links: [LINK],
    by: MAC.id,
  })
  await shown(
    <InviteDialog
      at={{ engine: team.engine, name: "team" }}
      others={[]}
      own
      onClose={() => {}}
    />
  )
  await tick(0)
  team.devices.push(PHONE)
  team.invited.push({ invitation: "this-one", device: PHONE.id })
  await tick(2000)
  expect(toasts).toEqual(["Roma's iPhone joined team"])
  const asked = team.call.mock.calls.map(([method]) => method)
  expect(asked).toContain("network.mine")
  expect(asked).not.toContain("network.list")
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
  await clear()

  // Its door went between the invitation and its link: that one is
  // dropped, and the dialog says why it has none (#5132).
  const went = machine([], madeWith({ links: [LINK] }))
  went.call.mockImplementationOnce(async () => {
    throw new Refused({ code: "conflict", message: "Nothing serves it." })
  })
  await shown(
    <InviteDialog
      at={{ engine: went.engine, name: "arc" }}
      others={[]}
      onClose={() => {}}
    />
  )
  await act(async () => {})
  expect(document.querySelector('[role="alert"]')?.textContent).toBe(
    "Nothing serves it."
  )
  expect(document.body.textContent).not.toContain("at the code")
  expect(went.command).toHaveBeenCalledWith("network.uninvite", {
    id: "invited",
  })
  await clear()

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
  const soon: Made = {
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
  // It says no id either: the invitation is good all the same.
  expect(document.body.textContent).toContain("not used yet")
  expect(document.body.textContent).not.toContain("in any more")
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
  const invitation: Made = {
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
    "On a computer, paste the link in Banda under Settings → Machines → Add a machine."
  )
})

test("one invitation switches both the code and link between the phone app and the browser", async () => {
  const relayLink = `https://relay.banda.so/#${"h".repeat(43)}.${"s".repeat(43)}`
  const invitation = madeWith({ links: [relayLink, LINK] })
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
  expect(dialog.textContent).toContain("Scan QR code")
  const [app, browser] =
    dialog.querySelectorAll<HTMLButtonElement>('[role="radio"]')
  const drawn = () =>
    dialog.querySelector('[role="img"] path')!.getAttribute("d")
  const phone = drawn()
  const copy = dialog.querySelector('[aria-label="Copy link"]')!
  expect(copy).toBeTruthy()
  expect(app!.getAttribute("aria-checked")).toBe("true")
  await act(() => browser!.click())
  expect(dialog.textContent).toContain(LINK)
  expect(dialog.textContent).not.toContain(relayLink)
  expect(dialog.textContent).not.toContain("Scan QR code")
  expect(dialog.textContent).toContain(
    "The code and the link open only on a device that shares a tailnet with arc."
  )
  expect(copy.isConnected).toBe(false)
  const web = drawn()
  await act(() => app!.click())
  expect(drawn()).toBe(phone)
  expect(dialog.textContent).toContain(relayLink)
  expect(arc.command).toHaveBeenCalledTimes(1)
  expect(phone).toBe(await codeOf(relayLink))
  expect(web).toBe(await codeOf(LINK))
})

test("an HTTP test relay keeps paste and the browser code, as the scanner requires HTTPS", async () => {
  const relay = "http://127.0.0.1:8123"
  const link = LINK.replace("https://arc.example.ts.net", relay)
  const dialog = await invited({ links: [link, LINK] }, relay)
  expect(dialog.textContent).toContain(link)
  expect(dialog.textContent).toContain("Paste the link")
  expect(dialog.textContent).not.toContain("Scan QR code")
  expect(dialog.querySelector('[role="radio"]')).toBeNull()
  expect(dialog.querySelector('[role="img"] path')!.getAttribute("d")).toBe(
    await codeOf(LINK)
  )
})

test("an invitation whose first link is the door's, as its relay lacks its pass, says it needs a shared tailnet, and one of a machine with no relay says nothing of it (#5168)", async () => {
  const relay = "https://relay.banda.so"
  const relayLink = `${relay}/#${"h".repeat(43)}.${"s".repeat(43)}`
  const says =
    "The code and the link open only on a device that shares a tailnet with arc."
  for (const links of [[LINK, relayLink], [LINK]]) {
    const dialog = await invited(
      { links },
      links.length > 1 ? relay : undefined
    )
    expect(dialog.textContent).toContain(LINK)
    expect(dialog.textContent).not.toContain(relayLink)
    expect(dialog.textContent?.includes(says)).toBe(links.length > 1)
    const drawn = dialog.querySelector("svg path")!.getAttribute("d")
    expect(await codeOf(LINK)).toBe(drawn)
  }
})

test("a link the relay refuses, of a machine that serves no door, warns as it is made and names the switch, an admin's to turn (#5174)", async () => {
  const relay = "https://relay.banda.so"
  const relayLink = `${relay}/#${"h".repeat(43)}.${"s".repeat(43)}`
  const drawn = async (
    links: string[],
    relay_refuses: boolean | undefined,
    own: boolean,
    says = relay
  ) => (await invited({ links, relay_refuses }, says, own)).textContent
  const cannot = "A new device cannot open this link over the internet."
  const any = "It reaches the machine from any network"
  const mine = await drawn([relayLink], true, false)
  expect(mine).toContain(
    `${cannot} Check that “Reach this machine from your other devices” is on for arc in Settings → Machines, then make a new link: that one opens on a device that shares a tailnet with arc.`
  )
  expect(mine).not.toContain("Scan QR code")
  expect(mine).not.toContain(any)
  expect(await drawn([relayLink], true, true)).toContain(
    `${cannot} Ask an admin of arc to check that “Reach this machine from your other devices” is on there, then make a new link:`
  )
  // The engine's word holds where the window's of the relay is an old one.
  const moved = await drawn([relayLink], true, false, "https://old.example")
  expect(moved).toContain(cannot)
  expect(moved).toContain("Paste the link in Banda on the device")
  // The door's link is there to hand, and says what it needs.
  expect(await drawn([LINK, relayLink], true, false)).not.toContain(cannot)
  // The relay takes it, or the engine is from before it says.
  for (const refuses of [false, undefined]) {
    const said = await drawn([relayLink], refuses, false)
    expect(said).not.toContain(cannot)
    expect(said).toContain(any)
  }
})

test("while the relay has not said whether it lets a new device in, the dialog says so, and what it answers once it has (#5222)", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] })
  const relay = "https://relay.banda.so"
  const relayLink = `${relay}/#${"h".repeat(43)}.${"s".repeat(43)}`
  const unheard =
    "Banda is still checking whether a new device can open this link over the internet."
  const any = "It reaches the machine from any network"
  /** What the dialog says once the relay spoke, and the link is `then`. */
  const spoke = async (then: Omit<Link, "secret">) => {
    await clear()
    const invite = madeWith({ links: [relayLink], relay_silent: true })
    const arc = machine([MAC], invite)
    await shown(
      <InviteDialog
        at={{ engine: arc.engine, name: "arc" }}
        others={[]}
        relay={relay}
        onClose={() => {}}
      />
    )
    const dialog = document.querySelector("[data-invite]")!
    await tick(2000)
    expect(dialog.textContent).toContain(unheard)
    expect(dialog.textContent).not.toContain(any)
    expect(dialog.textContent).not.toContain("Scan QR code")
    expect(dialog.textContent).toContain("Paste the link in Banda on the")
    Object.assign(invite, { relay_silent: false, ...then })
    await tick(2000)
    expect(dialog.textContent).not.toContain(unheard)
    return dialog.textContent
  }
  expect(await spoke({ links: [relayLink] })).toContain(any)
  expect(await spoke({ links: [relayLink], relay_refuses: true })).toContain(
    "A new device cannot open this link over the internet."
  )
  // Where a door is served, its link is the one to hand then.
  const handed = await spoke({ links: [LINK, relayLink], relay_refuses: true })
  expect(handed).toContain(LINK)
  expect(handed).not.toContain(relayLink)
})

test("a relay taken off its machine while it was silent is waited for no more: the dialog says why there is no link (#5132)", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] })
  const relay = "https://relay.banda.so"
  const link = `${relay}/#${"h".repeat(43)}.${"s".repeat(43)}`
  const arc = machine([MAC], madeWith({ links: [link], relay_silent: true }))
  await shown(
    <InviteDialog
      at={{ engine: arc.engine, name: "arc" }}
      others={[]}
      relay={relay}
      onClose={() => {}}
    />
  )
  const said = () => document.querySelector("[data-invite]")!.textContent
  await tick(0)
  expect(said()).toContain("Banda is still checking")
  const answered = arc.call.getMockImplementation()!
  arc.call.mockImplementation(async (method, params) => {
    if (method !== "network.invitation") return answered(method, params)
    throw new Refused({ code: "conflict", message: "Nothing serves it." })
  })
  await tick(2000)
  expect(said()).toContain("Nothing serves it.")
  expect(said()).not.toContain("Banda is still checking")
  expect(said()).not.toContain(link)
  // A device that has the link by then is still seen as it comes in.
  arc.devices.push(PHONE)
  arc.invited.push({ invitation: "invited", device: PHONE.id })
  await tick(2000)
  expect(said()).toContain("joined arc.")
  expect(said()).not.toContain("Nothing serves it.")
})

test("the relay's link is told from a door's by what the machine says, not by the relay the window read before (#5382)", async () => {
  const relayLink = `https://relay.banda.so/#${"h".repeat(43)}.${"s".repeat(43)}`
  // The relay the window read as it opened: none, or one changed since.
  for (const relay of [undefined, "https://relay.before.example"]) {
    const dialog = await invited(
      { links: [relayLink], relay_link: relayLink },
      relay
    )
    expect(dialog.textContent).toContain(relayLink)
    expect(dialog.textContent).toContain(
      "On a computer, paste the link in Banda"
    )
  }
})

test("while the relay is silent a door heard late is handed, and what the relay said once stays (#5222)", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] })
  const relayLink = `https://relay.banda.so/#${"h".repeat(43)}.${"s".repeat(43)}`
  const invite = madeWith({ links: [relayLink], relay_silent: true })
  const arc = machine([MAC], invite)
  await shown(
    <InviteDialog
      at={{ engine: arc.engine, name: "arc" }}
      others={[]}
      relay="https://relay.banda.so"
      onClose={() => {}}
    />
  )
  const said = () => document.querySelector("[data-invite]")!.textContent
  await tick(0)
  expect(said()).toContain(relayLink)
  // As the engine orders them till the relay says it lacks the pass.
  invite.links = [relayLink, LINK]
  await tick(2000)
  expect(said()).toContain("The code is for a phone on your tailnet.")
  Object.assign(invite, {
    links: [LINK, relayLink],
    relay_silent: false,
    relay_refuses: true,
  })
  await tick(2000)
  expect(said()).toContain(LINK)
  expect(said()).not.toContain("cannot open this link")
  // The machine loses its relay again: the link handed is still the one.
  Object.assign(invite, { relay_silent: true, relay_refuses: false })
  await tick(6000)
  expect(said()).toContain(LINK)
  expect(said()).not.toContain("Banda is still checking")
})

test("a link whose time ran out while the relay was silent is checked no more, nor said to be (#5222)", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] })
  const relay = "https://relay.banda.so"
  const links = [`${relay}/#${"h".repeat(43)}.${"s".repeat(43)}`]
  const soon = {
    ...madeWith({ links, relay_silent: true }),
    until: Date.now() + 1500,
  }
  await shown(
    <InviteDialog
      at={{ engine: machine([MAC], soon).engine, name: "arc" }}
      others={[]}
      relay={relay}
      onClose={() => {}}
    />
  )
  const said = () => document.querySelector("[data-invite]")!.textContent
  await tick(0)
  expect(said()).toContain("Banda is still checking")
  await tick(2000)
  expect(said()).toContain("Its time ran out.")
  expect(said()).not.toContain("Banda is still checking")
  expect(said()).not.toContain("reaches the machine from any network")
})

test("an invitation for a member asks their role and name first, draws the tailnet's code beside a relay's link, watches every invitation it made, and keeps one it could not cancel (ADR 0179, decision 15)", async () => {
  vi.useFakeTimers({
    toFake: [
      "setInterval",
      "clearInterval",
      "setTimeout",
      "clearTimeout",
      "Date",
    ],
  })
  const relayLink = `https://relay.banda.so/#${"h".repeat(43)}.${"s".repeat(43)}`
  const made = (n: number, until: number): Made => ({
    secret: "s".repeat(43),
    host_key: "h".repeat(43),
    id: `invitation-${n}`,
    until,
    // The second is made once the relay lacks its pass and no door is
    // served (#5174).
    links: n === 1 ? [relayLink, LINK] : [relayLink],
    relay_refuses: n > 1,
    by: MAC.id,
  })
  const invited: { invitation: string; device: PairedDevice["id"] }[] = []
  const devices: PairedDevice[] = []
  let n = 0
  let refuse = true
  const command = vi.fn(async (method: string, params: object) => {
    if (method === "network.invite")
      return made(++n, Date.now() + (n === 1 ? 1500 : 5 * 60_000))
    if (method === "network.uninvite" && refuse) {
      refuse = false
      throw new Refused({ code: "internal", message: "Not dropped." })
    }
    return params && null
  })
  const call = vi.fn(async () => ({ devices, invited, doors: [] }))
  const engine = { command, call } as unknown as Engine
  const closed = vi.fn()
  await shown(
    <InviteDialog
      at={{ engine, name: "team" }}
      others={[]}
      relay="https://relay.banda.so"
      member
      onClose={closed}
    />
  )
  const dialog = document.querySelector("[data-invite]")!
  const button = (name: string) =>
    [...document.querySelectorAll("button")].find(
      (one) => one.textContent === name
    )!
  // Nothing is made before a name: Member, and the warning, by default.
  expect(dialog.getAttribute("data-invite")).toBe("choosing")
  expect(dialog.textContent).toContain(
    "Members run programs as team's own user"
  )
  expect(button("Make a link").disabled).toBe(true)
  expect(command).not.toHaveBeenCalled()
  const field = dialog.querySelector<HTMLInputElement>(
    'input[aria-label="Their name"]'
  )!
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )!.set!
    set.call(field, " Lena ")
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => button("Make a link").click())
  await tick(0)
  expect(command).toHaveBeenCalledWith("network.invite", {
    role: "member",
    name: "Lena",
  })
  expect(dialog.textContent).toContain("Invite Lena as member")
  // The link is the relay's; the code, the tailnet's.
  expect(dialog.textContent).toContain(relayLink)
  const drawn = dialog.querySelector("svg path")!.getAttribute("d")
  expect(await codeOf(LINK)).toBe(drawn)

  // Its time runs out, and a new one is made: one that came by the
  // first still counts.
  await tick(2000)
  await act(async () => button("Make a new one").click())
  await tick(0)
  expect(dialog.textContent).toContain("Invite Lena as member")
  expect(dialog.textContent).toContain(
    "Lena's device cannot open this link over the internet. Check that “Reach this machine from your other devices” is on for team in Settings → Machines, then make a new link: that one opens over a tailnet you share."
  )
  // Cancelling fails: the invitation stays, with why, to cancel again.
  await act(async () => button("Cancel the invitation").click())
  await tick(0)
  expect(dialog.querySelector('[role="alert"]')?.textContent).toBe(
    "Not dropped."
  )
  expect(dialog.getAttribute("data-invite")).toBe("made")
  expect(closed).not.toHaveBeenCalled()
  expect(button("Cancel the invitation")).toBeDefined()
  devices.push({ ...PHONE, id: "lena" as PairedDevice["id"], person: "p-lena" })
  invited.push({
    invitation: "invitation-1",
    device: "lena" as PairedDevice["id"],
  })
  await tick(2000)
  expect(dialog.getAttribute("data-invite")).toBe("joined")
  // The words of the invitation stay.
  expect(dialog.textContent).toContain("Invite Lena as member")
  expect(dialog.textContent).toContain("Lena joined team as member.")
  expect(toasts).toEqual(["Lena joined team as member"])
  expect(
    command.mock.calls.filter(([method]) => method === "network.uninvite")
  ).toEqual([["network.uninvite", { id: "invitation-2" }]])
})

test("the owner with no name yet names themselves in the first member's invitation, once, before its link is made, and one refused is asked again (ADR 0179, decision 23)", async () => {
  const asked: [string, object][] = []
  let refuse = true
  const command = vi.fn(async (method: string, params: object) => {
    asked.push([method, params])
    if (method === "members.name" && refuse) {
      refuse = false
      throw new Refused({ code: "invalid", message: "Not that name." })
    }
    if (method === "network.invite")
      return {
        secret: "s".repeat(43),
        host_key: "h".repeat(43),
        id: "invitation-1",
        until: Date.now() + 60_000,
        links: [LINK],
        by: MAC.id,
      }
    return null
  })
  const call = vi.fn(async () => ({ devices: [], invited: [], doors: [] }))
  const engine = { command, call } as unknown as Engine
  await shown(
    <InviteDialog
      at={{ engine, name: "team" }}
      others={[]}
      member
      nameYourself
      onClose={() => {}}
    />
  )
  const dialog = document.querySelector("[data-invite]")!
  expect(dialog.textContent).toContain(
    "How members see you on team. Asked once."
  )
  const make = () =>
    [...document.querySelectorAll("button")].find(
      (one) => one.textContent === "Make a link"
    )!
  const type = (label: string, value: string) =>
    act(async () => {
      const field = dialog.querySelector<HTMLInputElement>(
        `input[aria-label="${label}"]`
      )!
      Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value"
      )!.set!.call(field, value)
      field.dispatchEvent(new Event("input", { bubbles: true }))
    })
  // Their name alone is not enough: the owner's is asked too.
  await type("Their name", "Lena")
  expect(make().disabled).toBe(true)
  await type("Your name", " Roma ")
  expect(make().disabled).toBe(false)
  // Refused: back to the names, with why, and no link made.
  await act(async () => make().click())
  await act(async () => {})
  expect(dialog.getAttribute("data-invite")).toBe("choosing")
  expect(dialog.querySelector('[role="alert"]')?.textContent).toBe(
    "Not that name."
  )
  await act(async () => make().click())
  await act(async () => {})
  expect(asked).toEqual([
    ["members.name", { name: "Roma" }],
    ["members.name", { name: "Roma" }],
    ["network.invite", { role: "member", name: "Lena" }],
  ])
  expect(dialog.getAttribute("data-invite")).toBe("made")
})

test("a member's invitation opened by a device whose ID the machine knows by another Banda asks the admin, who reads the name it was known by and whose its record will be before letting it in, or keeps it out (#5175)", async () => {
  vi.useFakeTimers({
    toFake: ["setInterval", "clearInterval", "Date"],
  })
  const asked: [string, object][] = []
  let known: object = { name: "Bob", member: true }
  let refuse = true
  const command = vi.fn(async (method: string, params: object) => {
    asked.push([method, params])
    if (method === "network.invite")
      return {
        secret: "s".repeat(43),
        host_key: "h".repeat(43),
        id: "invitation-1",
        until: Date.now() + 60_000,
        links: [LINK],
      }
    if (method === "network.let_in" && refuse) {
      refuse = false
      throw new Refused({ code: "forbidden", message: "Not let in." })
    }
    return null
  })
  const claimed: object[] = []
  const devices: PairedDevice[] = []
  const invited: Used[] = []
  const call = vi.fn(async (method: string) =>
    method === "members.known"
      ? known
      : { devices, invited, claimed: [...claimed], doors: [] }
  )
  const closed = vi.fn()
  await shown(
    <InviteDialog
      at={{ engine: { command, call } as unknown as Engine, name: "team" }}
      others={[]}
      member
      onClose={closed}
    />
  )
  const dialog = document.querySelector("[data-invite]")!
  const button = (name: string) =>
    [...document.querySelectorAll("button")].find(
      (one) => one.textContent === name
    )
  await act(async () => {
    const field = dialog.querySelector("input")!
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )!.set!.call(field, "Ann")
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => button("Make a link")!.click())
  await tick(0)

  // Another invitation's is not this one's to decide; the owner's ID is
  // no one's to give.
  claimed.push({ invitation: "invitation-0", person: "p" })
  await tick(2000)
  expect(dialog.querySelector("[data-claimed]")).toBeNull()
  claimed.push({ invitation: "invitation-1", person: "p" })
  known = { owner: true }
  await tick(2000)
  expect(dialog.querySelector("[data-claimed]")).toBeNull()

  // A member has the ID: they go first, and nothing is offered.
  known = { name: "Bob", member: true }
  await tick(2000)
  expect(dialog.textContent).toContain(
    "Bob is a member of team. This device says it is Bob's, but with a different Banda than before."
  )
  expect(dialog.textContent).toContain("remove that member first")
  expect(button("Let in as Ann")).toBeUndefined()

  // Out: the name the machine knew the ID by, and whose the record will be.
  known = { name: "Bob" }
  await tick(2000)
  expect(dialog.textContent).toContain(
    "Bob was a member of team. This device says it is Bob's, but with a different Banda than before."
  )
  expect(dialog.textContent).toContain(
    "Let it in as Ann only if Ann told you this device is theirs."
  )
  expect(dialog.textContent).toContain(
    "This device will have all that was done on team as Bob."
  )
  expect(dialog.textContent).not.toContain(LINK)
  // It came in place of "Done" as the member was removed, and takes no
  // click meant for that.
  expect(button("Let in as Ann")!.disabled).toBe(true)
  await tick(1000)
  expect(button("Let in as Ann")!.disabled).toBe(false)
  known = { name: "Ann" }
  await tick(1000)
  expect(dialog.textContent).toContain("told you they set Banda up again.")
  expect(button("Let in as Ann")!.disabled).toBe(true)

  // The machine says it waits no more, as where the invitation was spent.
  const [, waits] = claimed.splice(0)
  await tick(2000)
  expect(button("Let in as Ann")).toBeUndefined()
  claimed.push(waits!)
  await tick(2000)

  // A click that was on its way as the button came lets no one in.
  asked.splice(0)
  await act(async () => button("Let in as Ann")!.click())
  await tick(0)
  expect(asked).toEqual([])
  await tick(1000)

  // Refused: it is said, and asked again; then the link lets them in.
  await act(async () => button("Let in as Ann")!.click())
  await tick(0)
  expect(dialog.querySelector('[role="alert"]')?.textContent).toBe(
    "Not let in."
  )
  asked.splice(0)
  await act(async () => button("Let in as Ann")!.click())
  await tick(0)
  expect(asked).toEqual([
    ["members.free", { person: "p" }],
    ["network.let_in", { id: "invitation-1", person: "p" }],
  ])
  expect(dialog.textContent).toContain("Ask Ann to try again.")
  expect(dialog.textContent).toContain(LINK)
  expect(closed).not.toHaveBeenCalled()

  // The link is asked for no more once they came in.
  const device = "laptop" as PairedDevice["id"]
  devices.push({ ...PHONE, id: device, person: "p" })
  invited.push({ invitation: "invitation-1", device })
  await tick(2000)
  expect(dialog.textContent).toContain("Ann joined team as member.")
  expect(dialog.textContent).not.toContain("try again")
  expect(button("Done")).toBeDefined()
})

test("a member's invitation whose dialog was closed is opened again while it is good, with what became of it, beside a way to invite someone else (#2771)", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] })
  let made = 0
  const command = vi.fn(async (method: string) =>
    method === "network.invite"
      ? {
          secret: "s".repeat(43),
          host_key: "h".repeat(43),
          id: `invitation-${++made}`,
          until: Date.now() + 60_000,
          links: [`${LINK}${made}`],
        }
      : null
  )
  const claimed: object[] = []
  const devices: PairedDevice[] = []
  const invited: Used[] = []
  const forgot = new Set<string>()
  const call = vi.fn(async (method: string, params: { id?: string }) => {
    if (method === "members.known") return { name: "Ann" }
    if (method !== "network.invitation")
      return { devices, invited, claimed: [...claimed], doors: [] }
    const { id = "" } = params
    if (forgot.has(id) || invited.some((one) => one.invitation === id))
      throw new Refused({ code: "not_found", message: "Make a new one." })
    return { links: [`${LINK}${id.split("-")[1]}`] }
  })
  const engine = { command, call } as unknown as Engine
  const open = async (at = engine, member = true) => {
    await clear()
    await shown(
      <InviteDialog
        at={{ engine: at, name: "team" }}
        others={[]}
        member={member}
        onClose={() => {}}
      />
    )
    await tick(0)
  }
  const said = () => document.querySelector("[data-invite]")!.textContent
  const button = (name: string) =>
    [...document.querySelectorAll("button")].find(
      (one) => one.textContent === name
    )
  const press = async (name: string) => {
    await act(async () => button(name)!.click())
    await tick(0)
  }
  const invite = async (name: string) => {
    await act(async () => {
      const field = document.querySelector("[data-invite] input")!
      Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value"
      )!.set!.call(field, name)
      field.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await press("Make a link")
  }
  await open()
  await invite("Ann")
  expect(button("Invite someone else")).toBeUndefined()

  // Closed, and opened again: the same one, and no other is made.
  await open()
  expect(said()).toContain("Invite Ann as member")
  expect(said()).toContain(`${LINK}1`)
  expect(button("Invite someone else")).toBeDefined()
  expect(made).toBe(1)
  // Another machine's dialog has none, and a device's is its own.
  await open({ command, call } as unknown as Engine)
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()

  // A device's, cancelled on that machine, leaves the member's.
  await open(engine, false)
  await press("Cancel the invitation")
  await open()
  expect(said()).toContain(`${LINK}1`)

  // Refused while it was closed: the question shows as it opens, and the
  // admin's answer stays with it.
  claimed.push({ invitation: "invitation-1", person: "p" })
  await open()
  expect(said()).toContain("A device was not let in, and waits for you.")
  expect(button("Invite someone else")).toBeDefined()
  await tick(1000)
  // Closed before the machine answered, it is known still.
  act(() => button("Let in as Ann")!.click())
  await clear()
  await tick(0)
  claimed.splice(0)
  await open()
  expect(said()).toContain("Ask Ann to try again.")

  // Someone else's is asked for anew; left there, the first waits still.
  await press("Invite someone else")
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()
  await open()
  expect(said()).toContain(`${LINK}1`)

  // And so it does where the other could not be made.
  command.mockImplementationOnce(async () => {
    throw new Refused({ code: "conflict", message: "Too many." })
  })
  await press("Invite someone else")
  await invite("Bob")
  expect(said()).toContain("Too many.")
  await open()
  expect(said()).toContain(`${LINK}1`)

  // Ann's device is not taken for the one invited after her.
  await press("Invite someone else")
  await invite("Bob")
  devices.push({ ...PHONE, id: "hers" as PairedDevice["id"] })
  invited.push({
    invitation: "invitation-1",
    device: "hers" as PairedDevice["id"],
  })
  await tick(2000)
  expect(said()).toContain("Invite Bob as member")
  expect(said()).toContain(`${LINK}${made}`)

  // Let in while it was closed: said once, and the next begins anew.
  invited.push({
    invitation: `invitation-${made}`,
    device: "his" as PairedDevice["id"],
  })
  devices.push({ ...PHONE, id: "his" as PairedDevice["id"] })
  await open()
  expect(said()).toContain("Bob joined team as member.")
  await open()
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()

  // One the machine forgot as it started again, one whose device was
  // removed since, one dropped and one out of time are opened no more.
  await invite("Eve")
  const eves = `invitation-${made}`
  forgot.add(eves)
  await open()
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()
  // It says the same while a device comes in by it: asked again, it knows.
  forgot.delete(eves)
  await open()
  expect(said()).toContain("Invite Eve as member")
  // Shown at once, before the machine answers, which another asked for
  // meanwhile does not wait for either.
  let answers = () => {}
  call.mockImplementationOnce(
    () => new Promise((done) => (answers = () => done({ links: ["late"] })))
  )
  await open()
  expect(said()).toContain("Invite Eve as member")
  expect(said()).toContain(LINK)
  await press("Invite someone else")
  await act(async () => answers())
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()
  forgot.add(eves)
  call.mockImplementationOnce(async () => {
    throw new Error("The connection is down.")
  })
  await open()
  expect(said()).toContain("Invite Eve as member")
  // Nor is one lost whose machine has no link to hand now, as its door
  // went: that is said in the link's place till the door is back (#5132).
  forgot.delete(eves)
  let nowhere = true
  const answered = call.getMockImplementation()!
  call.mockImplementation(async (method, params) => {
    if (method === "network.invitation" && nowhere)
      throw new Refused({ code: "conflict", message: "Nothing serves it." })
    return answered(method, params)
  })
  await open()
  await tick(2000)
  expect(said()).toContain("Invite Eve as member")
  expect(said()).toContain("Nothing serves it.")
  expect(said()).not.toContain(LINK)
  expect(said()).not.toContain("at the code")
  expect(button("Cancel the invitation")).toBeDefined()
  nowhere = false
  await tick(2000)
  expect(said()).toContain(LINK)
  expect(said()).not.toContain("Nothing serves it.")
  forgot.add(eves)
  await open()
  await invite("Flo")
  const gone = "gone" as PairedDevice["id"]
  devices.push({ ...PHONE, id: gone, removed_at: 3 })
  invited.push({ invitation: `invitation-${made}`, device: gone })
  await open()
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()
  // Nor is that device taken for the next one's.
  await invite("Gus")
  const comes = "comes" as PairedDevice["id"]
  devices.push({ ...PHONE, id: comes })
  invited.push({ invitation: `invitation-${made}`, device: comes })
  await tick(2000)
  expect(said()).toContain("Gus joined team as member.")
  await open()
  await invite("Cy")
  await press("Cancel the invitation")
  await open()
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()
  // Closed while its link was being made, it waits all the same.
  let answer = () => {}
  const mocked = command.getMockImplementation()!
  command.mockImplementationOnce(async (method) => {
    await new Promise<void>((done) => (answer = done))
    return mocked(method)
  })
  await invite("Di")
  await clear()
  await act(async () => answer())
  await open()
  expect(said()).toContain("Invite Di as member")
  await tick(61_000)
  await open()
  expect(document.querySelector("[data-invite=choosing]")).not.toBeNull()
})

test("an invitation the machine says lets no one in any more shows so, with a new one to make, and one a device is using now or an older engine keeps does not (#5281)", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] })
  let made = 0
  const command = vi.fn<(method: string, sent?: object) => Promise<unknown>>(
    async (method) =>
      method === "network.invite"
        ? {
            secret: "s".repeat(43),
            host_key: "h".repeat(43),
            id: `invitation-${++made}`,
            until: Date.now() + 60_000,
            links: [`${LINK}${made}`],
          }
        : null
  )
  let waits: string[] | undefined
  let invited: object[] = []
  const claimed: object[] = []
  let answers = Promise.resolve()
  const call = vi.fn(async (method: string) => {
    if (method === "members.known") return { name: "Ann" }
    // In use, or gone: the machine says the same.
    if (method === "network.invitation")
      throw new Refused({ code: "not_found", message: "Make a new one." })
    const says = { devices: [], invited, claimed: [...claimed], waits }
    await answers
    return { ...says, doors: [] }
  })
  const engine = { command, call } as unknown as Engine
  const open = async (member: boolean) => {
    await clear()
    await shown(
      <InviteDialog
        at={{ engine, name: "team" }}
        others={[]}
        member={member}
        onClose={() => {}}
      />
    )
    await tick(0)
  }
  const said = () => document.querySelector("[data-invite]")!.textContent
  const button = (name: string) =>
    [...document.querySelectorAll("button")].find(
      (one) => one.textContent === name
    )
  const press = async (name: string) => {
    await act(async () => button(name)!.click())
    await tick(0)
  }
  const gone =
    "This invitation lets no one in any more. If Ann is not in yet, make a new one and give them the new link."
  await open(true)
  await act(async () => {
    const field = document.querySelector("[data-invite] input")!
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )!.set!.call(field, "Ann")
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await press("Make a link")
  // An older engine says nothing of it.
  await tick(2000)
  expect(said()).not.toContain(gone)
  waits = ["invitation-1"]
  await tick(2000)
  expect(said()).toContain("not used yet")

  // Opened again while a device uses it: it is shown as it was.
  await open(true)
  expect(said()).toContain(`${LINK}1`)
  expect(button("Cancel the invitation")).toBeDefined()

  // Nor is one gone by which a device came in as the machine read them.
  waits = []
  invited = [{ invitation: "invitation-1", device: "d" }]
  await tick(2000)
  expect(said()).not.toContain(gone)

  invited = []
  await tick(2000)
  expect(said()).toContain(gone)
  expect(said()).not.toContain("not used yet")
  expect(button("Cancel the invitation")).toBeUndefined()
  // And as it is opened again, with the role and name it had.
  await open(true)
  expect(said()).toContain(gone)
  expect(button("Invite someone else")).toBeDefined()
  waits = ["invitation-2"]
  await press("Make a new one")
  await tick(2000)
  expect(command).toHaveBeenLastCalledWith("network.invite", {
    role: "member",
    name: "Ann",
  })
  expect(said()).not.toContain(gone)
  expect(said()).toContain(`${LINK}2`)

  // Let in by an admin. A look that began before says nothing after; where
  // the machine asks again, so does the dialog.
  claimed.push({ invitation: "invitation-2", person: "p" })
  await tick(3000)
  let answer = () => {}
  answers = new Promise((done) => (answer = done))
  await tick(2000)
  await press("Let in as Ann")
  await act(async () => answer())
  await tick(0)
  expect(said()).toContain("Ask Ann to try again.")
  await tick(3000)
  expect(said()).toContain("A device was not let in, and waits for you.")
  expect(button("Let in as Ann")).toBeDefined()

  // One for a device of one's own.
  await open(false)
  await tick(2000)
  expect(said()).toContain(
    "This invitation lets no device in any more. Make a new one."
  )
})
