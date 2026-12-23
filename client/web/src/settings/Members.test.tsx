// @vitest-environment happy-dom
/**
 * A machine's Members (ADR 0179; variant A): an admin, as the engine
 * marks the caller's own entry, changes roles and removes members but the
 * owner; another reads; the engine's refusal is said in the row; an
 * invitation carries a role and a name, and is dropped by Cancel.
 */
import { type Engine, type Member, Refused } from "@banda/contract"
import type { PairedDevice } from "@banda/contract/network"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { Members, useMembers } from "./Members"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

/** What a test drew: unmounted after it, as a timer left by one would
 * fire with the test's page gone (#3915). */
const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
})

const OWNER: Member = { person: "p-roma", role: "admin", owner: true }
const ANN: Member = {
  person: "p-ann",
  role: "member",
  name: "Ann",
  invited_by: "p-roma",
  since: Date.UTC(2026, 11, 3, 12),
}

const ARCM: PairedDevice = {
  id: "d-arcm" as PairedDevice["id"],
  name: "arcm",
  kind: "desktop",
  key: "k",
  here: false,
  added_at: 1,
  person: ANN.person,
}

/** A machine whose members are `members`, which lets this device read
 * its devices where `listed`, and refuses each change with `refusal`. */
function machine(members: Member[], listed: boolean, refusal?: Refused) {
  const call = vi.fn(async (method: string) => {
    if (method === "members.list") return members
    if (method === "network.invitation")
      return { secret: "s", links: ["https://relay.test/#h.s"] }
    if (method === "network.list") {
      if (!listed)
        throw new Refused({
          code: "forbidden",
          message: "Only the owner or an admin of arc changes this.",
        })
      return { devices: [ARCM], invited: [], doors: [] }
    }
    throw new Error(method)
  })
  const command = vi.fn(async (method: string) => {
    if (refusal) throw refusal
    if (method === "network.invite")
      return { host_key: "h", id: "inv-1", until: Date.now() + 60_000 }
    return null
  })
  return { call, command } as unknown as Engine & {
    call: typeof call
    command: typeof command
  }
}

function Shown({ engine }: { engine: Engine }) {
  const members = useMembers(engine)
  return <Members engine={engine} name="team" {...members} />
}

async function shown(engine: Engine) {
  const root = document.createElement("div")
  document.body.append(root)
  roots.push(createRoot(root))
  await act(async () => roots.at(-1)!.render(<Shown engine={engine} />))
  await act(async () => {})
  return root
}

const button = (root: ParentNode, name: string) =>
  [...root.querySelectorAll<HTMLButtonElement>("button")].find(
    (one) => one.textContent === name || one.getAttribute("aria-label") === name
  )

/** `member` as the caller, with what the engine says they may do. */
const you = (member: Member): Member => ({
  ...member,
  you: true,
  may: member.role === "admin" ? ["read", "administer"] : ["read"],
})

test("an admin sees each member's role to change and Remove, but on the owner's row, and Invite", async () => {
  const root = await shown(machine([you(OWNER), ANN], true))
  expect(root.textContent).toContain("Members")
  expect(root.textContent).toContain("1 device · invited by You, Dec 3")
  expect(button(root, "Ann's role")).toBeDefined()
  expect(button(root, "More for Ann")).toBeDefined()
  // The owner's row: their role, and nothing to change it with.
  const owner = root.querySelector('[data-member="admin"]')!
  expect(owner.textContent).toMatch(/^YYou.*Admin$/)
  expect(owner.querySelector("button")).toBeNull()
  expect(button(root, "Invite…")).toBeDefined()
})

test("a member reads the list, theirs marked, with no control, no count and no Invite, whatever else they may read", async () => {
  const root = await shown(machine([OWNER, you(ANN)], true))
  expect(root.textContent).toContain("team's Person")
  expect(root.textContent).toContain("Ann (you)")
  expect(root.querySelector("button")).toBeNull()
  const other = await shown(machine([OWNER, you(ANN)], false))
  expect(other.textContent).not.toContain("device")
})

test("the owner alone shows no list, only Invite; with no name yet, its invitation asks theirs, and once named no more", async () => {
  const root = await shown(machine([you(OWNER)], true))
  expect(root.textContent).not.toContain("Members")
  await act(async () => button(root, "Invite…")!.click())
  expect(document.querySelector('input[aria-label="Your name"]')).not.toBeNull()
  const named = await shown(machine([you({ ...OWNER, name: "Roma" })], true))
  await act(async () => button(named, "Invite…")!.click())
  expect(
    document.querySelectorAll('input[aria-label="Your name"]')
  ).toHaveLength(1)
})

test("Remove asks once in the row, and the engine's refusal is said there", async () => {
  const refusal = new Refused({
    code: "not_found",
    message:
      "Ann is no member of this machine: a Person comes in by an invitation.",
  })
  const engine = machine([you(OWNER), ANN], true, refusal)
  const root = await shown(engine)
  await act(async () => button(root, "More for Ann")!.click())
  const remove = [...document.querySelectorAll<HTMLElement>("[role=menuitem]")]
  await act(async () =>
    remove.find((one) => one.textContent === "Remove…")!.click()
  )
  expect(root.textContent).toContain(
    "Remove Ann? Their device loses team at once. Their own Agent accounts and GitHub token there are removed too."
  )
  await act(async () => button(root, "Remove")!.click())
  await act(async () => {})
  expect(engine.command).toHaveBeenCalledWith("members.remove", {
    person: ANN.person,
  })
  expect(root.querySelector("[role=alert]")?.textContent).toBe(refusal.message)
})

test("an invitation is made with the role picked and the name given, and Cancel drops it", async () => {
  const engine = machine([you({ ...OWNER, name: "Roma" })], true)
  const root = await shown(engine)
  await act(async () => button(root, "Invite…")!.click())
  // The viewer role is not given out yet (#3418).
  const roles = [...document.querySelectorAll<HTMLElement>("[role=radio]")]
  expect(roles.map((one) => one.textContent)).toEqual(["Admin", "Member"])
  expect(document.body.textContent).toContain("A member works in every")
  await act(async () => roles[0]!.click())
  expect(document.body.textContent).toContain("An admin does all a member does")
  expect(document.body.textContent).not.toContain("A member works in every")
  // No link without a name.
  expect(button(document, "Make a link")!.disabled).toBe(true)
  const field = document.querySelector<HTMLInputElement>(
    'input[aria-label="Their name"]'
  )!
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )!.set!
    set.call(field, "  Lena ")
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => button(document, "Make a link")!.click())
  await act(async () => {})
  expect(engine.command).toHaveBeenCalledWith("network.invite", {
    role: "admin",
    name: "Lena",
  })
  expect(document.body.textContent).toContain("Invite Lena as admin")
  expect(document.body.textContent).toContain("https://relay.test/#h.s")
  await act(async () => button(document, "Cancel the invitation")!.click())
  expect(engine.command).toHaveBeenCalledWith("network.uninvite", {
    id: "inv-1",
  })
})
