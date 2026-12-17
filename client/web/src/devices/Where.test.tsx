// @vitest-environment happy-dom
/**
 * Where a device joins or is removed (#2404): among the machines of one
 * network there is no choice, a line names them; a machine apart is one.
 */
import type { Engine } from "@banda/contract"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test } from "vitest"
import type { Reached } from "./asking"
import type { Besides } from "./network"
import { type Reach, reachOf, Where } from "./Where"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

/** What a test drew: unmounted after it, as what is left of one would run
 * with the test's page gone (#4030). */
const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
})

const reached = (name: string): Reached => ({ name, engine: {} as Engine })
const [arc, mac, box] = [reached("arc"), reached("m1pro"), reached("box")]

async function shown(said: Besides | undefined, value: Reach = "every") {
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  roots.push(root)
  await act(() =>
    root.render(
      <Where
        at={arc}
        said={said}
        value={value}
        onChange={() => {}}
        label="Where it joins"
        line={(machines) => `It joins your network: ${machines}.`}
        every={(machines) => ({ title: `Allow on ${machines}`, about: "All." })}
        network={(machines, apart) => ({
          title: `Only ${machines}`,
          about: `It asks again at ${apart}.`,
        })}
      />
    )
  )
  return document.body
}

test("in one network a line names its machines and nothing is chosen; a machine apart is a choice, with it or the network alone", async () => {
  // Before the machines said, its place is held; with no other
  // machine, nothing.
  expect((await shown(undefined)).textContent).toBe("…")
  document.body.replaceChildren()
  expect((await shown({ inside: [], apart: [] })).textContent).toBe("")
  document.body.replaceChildren()

  const one = await shown({ inside: [mac], apart: [] })
  expect(one.textContent).toBe("It joins your network: arc and m1pro.")
  expect(one.querySelector('[role="radiogroup"]')).toBeNull()
  document.body.replaceChildren()

  const two = await shown({ inside: [mac], apart: [box] })
  expect(two.querySelector('[role="radiogroup"]')).not.toBeNull()
  expect(two.textContent).toContain("Allow on arc, m1pro and box")
  expect(two.textContent).toContain("Only arc and m1pro")
  expect(two.textContent).toContain("It asks again at box.")
})

test("the network alone is its machines, every machine all of them, and all until the machines said", () => {
  const said = { inside: [mac], apart: [box] }
  expect(reachOf("every", [mac, box], said)).toEqual([mac, box])
  expect(reachOf("network", [mac, box], said)).toEqual([mac])
  expect(reachOf("network", [mac, box], undefined)).toEqual([mac, box])
})
