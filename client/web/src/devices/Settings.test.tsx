// @vitest-environment happy-dom
/**
 * Settings → Devices to each who reads it (#4060): an admin every device,
 * a member and a viewer their own, as the engine says them.
 */
import { Refused } from "@banda/contract"
import type { SectionProps } from "@banda/ui/settings"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"

// A browser that takes pushes, as a member's phone does.
vi.mock("./push", () => ({ useStand: () => "on" }))

const { DevicesSettings } = await import("./Settings")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
})

const forbidden = new Refused({
  code: "forbidden",
  message: "Only the owner or an admin of arc changes this.",
})

const PHONE = {
  id: "phone",
  name: "Ann's iPhone",
  kind: "phone",
  key: "phone-key",
  here: false,
  added_at: 1,
}

const LAPTOP = { ...PHONE, id: "laptop", name: "Ann's laptop" }

const MINE = {
  devices: [PHONE],
  invited: [],
  pushed: [],
  doors: ["https://team.example.ts.net"],
  // The browser the Person reads it on, paired by another key.
  calling: "browser",
}

/** The section of a machine that answers each method as `says` has it: a
 * refusal is thrown, and one it lacks is none of its engine's. */
async function shown(says: Record<string, unknown>) {
  const call = async (method: string) => {
    const said =
      says[method] ??
      new Refused({ code: "invalid", message: "No such.", unknown: method })
    if (said instanceof Refused) throw said
    return said
  }
  const props = {
    engine: { call, command: call, stream: () => () => {} },
  } as unknown as SectionProps
  const root = document.createElement("div")
  document.body.append(root)
  roots.push(createRoot(root))
  await act(async () => roots.at(-1)!.render(<DevicesSettings {...props} />))
  await act(async () => {})
  return root
}

/** The members of a machine whose caller may do `may`. */
const you = (...may: string[]) => [{ person: "ann", role: "x", you: true, may }]

/** Presses Remove on Ann's iPhone, and `then` before it is sure. */
async function removeAnns(root: HTMLElement, then = () => {}) {
  await act(async () =>
    root
      .querySelector<HTMLButtonElement>(`[aria-label="Remove Ann's iPhone…"]`)!
      .click()
  )
  then()
  const sure = [...document.querySelectorAll("button")].find(
    (one) => one.textContent === "Remove Ann's iPhone"
  )!
  await act(async () => sure.click())
}

test("a member sees their own devices, invites one, and removes one of them here alone", async () => {
  const removed = vi.fn(() => ({ removed: "removed" }))
  const root = await shown({
    "network.list": forbidden,
    "network.mine": MINE,
    "members.list": you("read", "write"),
    get "network.remove_own"() {
      return removed()
    },
  })
  expect(root.textContent).toContain("Yours on")
  expect(root.textContent).toContain("Ann's iPhone")
  expect(root.textContent).toContain("Invite a device")
  expect(root.textContent).toMatch(/Remove one and it is cut from/)
  expect(root.textContent).toMatch(/An admin of .+ sees every device\./)
  // Theirs on this machine alone: no other is offered.
  await removeAnns(root, () =>
    expect(document.body.textContent).not.toContain("From every machine")
  )
  expect(removed).toHaveBeenCalledOnce()
})

test.each([
  ["not theirs", "not_yours", "not yours"],
  // Hidden on its row; another window of the same device may ask still.
  ["the device in use", "this_device", "remove it from another"],
])("one that is %s is said so, and stays", async (_, removed, says) => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": MINE,
    "members.list": you("read", "write"),
    "network.remove_own": { removed },
  })
  await removeAnns(root)
  expect(document.querySelector('[role="alert"]')?.textContent).toContain(says)
})

test("a member of a machine served nowhere is not told to serve it", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": { ...MINE, doors: [] },
    "members.list": you("read", "write"),
  })
  expect(root.textContent).toContain("Ann's iPhone")
  expect(root.textContent).not.toMatch(/invite a device/i)
})

test("whose right does not read sees their own devices still, and invites none", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": MINE,
    "members.list": new Refused({ code: "internal", message: "Not now." }),
  })
  expect(root.textContent).toContain("Ann's iPhone")
  expect(root.textContent).not.toMatch(/invite a device/i)
  expect(root.querySelector(".text-destructive")).toBeNull()
})

test("a viewer sees their own devices, and invites and removes none", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": MINE,
    "members.list": you("read"),
  })
  expect(root.textContent).toContain("Ann's iPhone")
  expect(root.textContent).not.toMatch(/invite a device/i)
  expect(root.querySelector('[aria-label^="Remove"]')).toBeNull()
  expect(root.textContent).toMatch(/An admin of .+ sees every device/)
})

test("an admin sees every device, to remove, and who are members is not asked", async () => {
  const root = await shown({ "network.list": { ...MINE, guests: [] } })
  expect(root.textContent).toContain("Invite a device")
  expect(root.textContent).not.toContain("Yours on")
  expect(root.querySelector('[aria-label^="Remove Ann"]')).not.toBeNull()
})

test("a member of an engine that does not say which device asks removes none there", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": { ...MINE, calling: undefined },
    "members.list": you("read", "write"),
  })
  expect(root.textContent).toContain("Invite a device")
  expect(root.querySelector('[aria-label^="Remove"]')).toBeNull()
})

test.each([
  [
    "a member",
    {
      "network.list": forbidden,
      "network.mine": { ...MINE, calling: "phone" },
      "members.list": you("read", "write"),
    },
  ],
  ["an admin", { "network.list": { ...MINE, guests: [], calling: "phone" } }],
])(
  "the device %s reads this on says so, and is removed from another",
  async (_, says) => {
    const root = await shown(says)
    expect(root.querySelector('[data-device="phone"]')?.textContent).toContain(
      "this device"
    )
    expect(root.querySelector('[aria-label^="Remove Ann"]')).toBeNull()
  }
)

test("a device is offered for removal where the engine says it may be, and only there", async () => {
  const root = await shown({
    "network.list": {
      ...MINE,
      devices: [PHONE, LAPTOP],
      guests: [],
      removable: ["laptop"],
    },
  })
  expect(
    root.querySelector('[aria-label^="Remove Ann\'s laptop"]')
  ).not.toBeNull()
  // The phone is no device in use here, and still the engine says no.
  expect(root.querySelector('[aria-label^="Remove Ann\'s iPhone"]')).toBeNull()
})

test("a member is offered for removal what their engine says, and none where it says none", async () => {
  const mine = (removable: string[]) =>
    shown({
      "network.list": forbidden,
      "network.mine": { ...MINE, devices: [PHONE, LAPTOP], removable },
      "members.list": you("read", "write"),
    })
  const some = await mine(["laptop"])
  expect(
    some.querySelector('[aria-label^="Remove Ann\'s laptop"]')
  ).not.toBeNull()
  expect(some.querySelector('[aria-label^="Remove Ann\'s iPhone"]')).toBeNull()
  // None, where the rule the window kept would offer both.
  const none = await mine([])
  expect(none.querySelector('[aria-label^="Remove"]')).toBeNull()
  expect(none.textContent).not.toContain("Remove one and it is cut")
})

test("one who is no admin of an engine from before network.mine reads that an admin sees the devices, and no refusal", async () => {
  const root = await shown({ "network.list": forbidden })
  expect(root.textContent).toMatch(/An admin of .+ sees the devices/)
  expect(root.textContent).not.toContain("Invite a device")
  expect(root.querySelector(".text-destructive")).toBeNull()
  // Their own device's pushes stay theirs to turn.
  expect(root.querySelector('[data-key="push"]')).not.toBeNull()
})

test("why an engine that has network.mine refused it is said, and not taken for an older engine's", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": new Refused({
      code: "invalid",
      message: "devices.toml does not read.",
    }),
  })
  expect(root.querySelector(".text-destructive")?.textContent).toBe(
    "devices.toml does not read."
  )
})

test("a member with no device yet is not told that its request shows here", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": { ...MINE, devices: [] },
    "members.list": you("read", "write"),
  })
  expect(root.textContent).toMatch(/No device of yours has joined/)
  expect(root.textContent).not.toContain("request shows")
})

test("another refusal is said as the engine words it", async () => {
  const root = await shown({
    "network.list": new Refused({
      code: "invalid",
      message: "devices.toml does not read.",
    }),
  })
  expect(root.querySelector(".text-destructive")?.textContent).toBe(
    "devices.toml does not read."
  )
  expect(root.querySelector('[data-key="push"]')).not.toBeNull()
})

/** The button whose words are `named`, in the page or a dialog over it. */
const button = (named: string) =>
  [...document.querySelectorAll("button")].find(
    (one) => one.textContent === named
  )!

test("the owner makes the recovery phrase, and keeps it once they ticked they kept its words (#4210)", async () => {
  const phrased = vi.fn(() => ({ words: WORDS, recipient: "age1new" }))
  const kept = vi.fn(() => null)
  const root = await shown({
    "network.list": { ...MINE, guests: [], makes_recovery: true },
    get "network.phrase"() {
      return phrased()
    },
    get "network.keep_phrase"() {
      return kept()
    },
  })
  expect(root.textContent).toContain("Recovery phrase · for all your machines")
  expect(root.textContent).toContain("None yet")
  // None to replace: it is made at once, and shown.
  await act(async () => button("Make one…").click())
  expect(phrased).toHaveBeenCalledOnce()
  expect(document.body.textContent).toContain("Your recovery phrase")
  expect(button("Keep it").disabled).toBe(true)
  const tick = [...document.querySelectorAll("label")].find((one) =>
    one.textContent?.includes("I kept these words")
  )!
  await act(async () => tick.click())
  expect(button("Keep it").disabled).toBe(false)
  await act(async () => button("Keep it").click())
  expect(kept).toHaveBeenCalledOnce()
})

test("the owner asks before a new phrase replaces the one made", async () => {
  const phrased = vi.fn(() => ({ words: WORDS, recipient: "age1new" }))
  const root = await shown({
    "network.list": {
      ...MINE,
      guests: [],
      makes_recovery: true,
      recovery: Date.UTC(2026, 11, 12),
    },
    get "network.phrase"() {
      return phrased()
    },
  })
  expect(root.textContent).toContain("Made Dec 12")
  await act(async () => button("Make a new one…").click())
  expect(document.body.textContent).toContain("Make a new recovery phrase?")
  expect(phrased).not.toHaveBeenCalled()
  await act(async () => button("Make a new phrase").click())
  expect(phrased).toHaveBeenCalledOnce()
  expect(document.body.textContent).toContain("Your recovery phrase")
})

test("one kept meanwhile, as by a first backup, is read again, not replaced", async () => {
  const listed = vi.fn(() => ({ ...MINE, guests: [], makes_recovery: true }))
  const root = await shown({
    get "network.list"() {
      return listed()
    },
    "network.phrase": new Refused({
      code: "conflict",
      message: "A recovery phrase is kept already.",
    }),
  })
  expect(listed).toHaveBeenCalledOnce()
  await act(async () => button("Make one…").click())
  expect(listed).toHaveBeenCalledTimes(2)
  expect(document.body.textContent).not.toContain("Your recovery phrase")
  expect(root.textContent).not.toContain("kept already")
})

test.each([
  ["an admin who is not the owner", { makes_recovery: false }],
  ["an engine from before it", {}],
])("%s is shown no recovery phrase", async (_, says) => {
  const root = await shown({
    "network.list": { ...MINE, guests: [], recovery: 1, ...says },
  })
  expect(root.textContent).toContain("Ann's iPhone")
  expect(root.textContent).not.toContain("Recovery phrase")
})

const WORDS = Array.from({ length: 24 }, (_, at) => `word${at + 1}`)
