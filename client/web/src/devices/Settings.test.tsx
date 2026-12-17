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
  message: "Only an admin of this machine changes this.",
})

const PHONE = {
  id: "phone",
  name: "Ann's iPhone",
  kind: "phone",
  key: "phone-key",
  here: false,
  added_at: 1,
}

const MINE = {
  devices: [PHONE],
  invited: [],
  pushed: [],
  doors: ["https://team.example.ts.net"],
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
    engine: { call, stream: () => () => {} },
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

test("a member sees their own devices and invites one; removing is an admin's", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": MINE,
    "members.list": you("read", "write"),
  })
  expect(root.textContent).toContain("Yours on")
  expect(root.textContent).toContain("Ann's iPhone")
  expect(root.textContent).toContain("Invite a device")
  expect(root.textContent).toMatch(/An admin of .+ sees every device\./)
  expect(root.querySelector('[aria-label^="Remove"]')).toBeNull()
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

test("a viewer sees their own devices, and invites none", async () => {
  const root = await shown({
    "network.list": forbidden,
    "network.mine": MINE,
    "members.list": you("read"),
  })
  expect(root.textContent).toContain("Ann's iPhone")
  expect(root.textContent).not.toMatch(/invite a device/i)
})

test("an admin sees every device, to remove, and who are members is not asked", async () => {
  const root = await shown({ "network.list": { ...MINE, guests: [] } })
  expect(root.textContent).toContain("Invite a device")
  expect(root.textContent).not.toContain("Yours on")
  expect(root.querySelector('[aria-label^="Remove Ann"]')).not.toBeNull()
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
