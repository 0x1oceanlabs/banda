// @vitest-environment happy-dom
import type { Engine } from "@banda/contract"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import type * as Join from "./join"

vi.mock("../boot", () => ({
  device: { hosts: { suggestions: async () => [] } },
}))
const join = vi.hoisted(() => vi.fn())
vi.mock("./join", async (real) => ({ ...(await real<typeof Join>()), join }))

const { AddMachine } = await import("./AddMachine")
const { Kept } = await import("./join")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const linkTo = (door: string) =>
  `https://${door}.example.ts.net/#${"h".repeat(43)}.${"s".repeat(43)}`

test("a machine this window could not come in at as its Person is offered for its own link alone, and joined anyway with nothing brought (#2771)", async () => {
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  const engine = { call: async () => [] } as unknown as Engine
  const asking: { kept: (why: unknown) => void } = { kept: () => {} }
  join.mockImplementation(() => ({
    done: new Promise((_, refused) => (asking.kept = refused)),
    stop: () => {},
  }))
  const field = () => document.querySelector("input")!
  const types = (text: string) =>
    act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value"
      )!.set!.call(field(), text)
      field().dispatchEvent(new Event("input", { bubbles: true }))
    })
  const button = (name: string) =>
    [...document.querySelectorAll("button")].find(
      (one) => one.textContent === name
    )
  const click = (name: string) => act(async () => button(name)!.click())
  const isKept = () =>
    act(async () => asking.kept(new Kept("arc", "arc is too old.", true)))
  try {
    await act(async () =>
      root.render(
        <AddMachine
          engine={engine}
          here={undefined}
          hosts={[]}
          claude={{} as never}
        />
      )
    )
    await types(linkTo("arc"))
    await click("Connect")
    expect(join.mock.lastCall?.[0]).toMatchObject({
      door: "https://arc.example.ts.net",
    })
    expect(join.mock.lastCall?.[2]).toBe(engine)

    // Another link is pasted while the first is asked at: what is said of
    // the first is not offered for it.
    await types(linkTo("devbox"))
    await isKept()
    expect(document.body.textContent).toContain("arc is too old.")
    expect(button("Join anyway")).toBeUndefined()

    await types(linkTo("arc"))
    await click("Try again")
    expect(join.mock.lastCall?.[2]).toBe(engine)
    await isKept()
    await click("Join anyway")
    expect(join.mock.lastCall?.[0]).toMatchObject({
      door: "https://arc.example.ts.net",
    })
    expect(join.mock.lastCall?.[2]).toBeUndefined()
  } finally {
    await act(async () => root.unmount())
    document.body.replaceChildren()
  }
})
