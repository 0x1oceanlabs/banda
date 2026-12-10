// @vitest-environment happy-dom
/**
 * A machine's Members (ADR 0179; variant A): an admin, as the engine
 * marks the caller's own entry, changes roles and removes members but the
 * owner; another reads; the engine's refusal is said in the row.
 */
import { type Engine, type Member, Refused } from "@banda/contract"
import type { PairedDevice } from "@banda/contract/network"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { Members, useMembers } from "./Members"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => document.body.replaceChildren())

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
    if (method === "network.list") {
      if (!listed)
        throw new Refused({
          code: "forbidden",
          message: "Only an admin of this machine changes this.",
        })
      return { devices: [ARCM], invited: [], doors: [] }
    }
    throw new Error(method)
  })
  const command = vi.fn(async () => {
    if (refusal) throw refusal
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
  await act(async () => createRoot(root).render(<Shown engine={engine} />))
  await act(async () => {})
  return root
}

const button = (root: ParentNode, name: string) =>
  [...root.querySelectorAll<HTMLButtonElement>("button")].find(
    (one) => one.textContent === name || one.getAttribute("aria-label") === name
  )

const you = (member: Member): Member => ({ ...member, you: true })

test("an admin sees each member's role to change and Remove, but on the owner's row", async () => {
  const root = await shown(machine([you(OWNER), ANN], true))
  expect(root.textContent).toContain("Members")
  expect(root.textContent).toContain("1 device · invited by You, 3 Dec")
  expect(button(root, "Ann's role")).toBeDefined()
  expect(button(root, "More for Ann")).toBeDefined()
  // The owner's row: their role, and nothing to change it with.
  const owner = root.querySelector('[data-member="admin"]')!
  expect(owner.textContent).toMatch(/^YYou.*Admin$/)
  expect(owner.querySelector("button")).toBeNull()
})

test("a member reads the list, theirs marked, with no control, and no count, whatever else they may read", async () => {
  const root = await shown(machine([OWNER, you(ANN)], true))
  expect(root.textContent).toContain("Owner")
  expect(root.textContent).toContain("Ann (you)")
  expect(root.querySelector("button")).toBeNull()
  const other = await shown(machine([OWNER, you(ANN)], false))
  expect(other.textContent).not.toContain("device")
})

test("the owner alone shows no list", async () => {
  const root = await shown(machine([you(OWNER)], true))
  expect(root.textContent).toBe("")
})

test("Remove asks once in the row, and the engine's refusal is said there", async () => {
  const refusal = new Refused({
    code: "conflict",
    message: "This machine needs an admin: make another member one first.",
  })
  const engine = machine([you(OWNER), ANN], true, refusal)
  const root = await shown(engine)
  await act(async () => button(root, "More for Ann")!.click())
  const remove = [...document.querySelectorAll<HTMLElement>("[role=menuitem]")]
  await act(async () =>
    remove.find((one) => one.textContent === "Remove…")!.click()
  )
  expect(root.textContent).toContain(
    "Remove Ann? Their device loses team at once."
  )
  await act(async () => button(root, "Remove")!.click())
  await act(async () => {})
  expect(engine.command).toHaveBeenCalledWith("members.remove", {
    person: ANN.person,
  })
  expect(root.querySelector("[role=alert]")?.textContent).toBe(refusal.message)
})
