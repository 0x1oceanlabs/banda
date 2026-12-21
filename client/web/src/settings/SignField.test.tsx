// @vitest-environment happy-dom
import type { ProjectSummary, SignPick } from "@banda/contract"
import { loadIcons } from "@banda/ui/lib/icons"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test } from "vitest"
import { SignField } from "./SignField"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test("a click and Enter while a Project's first sign is saving reach the engine in order", async () => {
  await loadIcons()
  const project = {
    id: "work",
    name: "Work",
    sign: { kind: "icon", text: "star", picked: true },
  } as ProjectSummary
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  const picks: (SignPick | null)[] = []
  let finish!: () => void
  const first = new Promise<void>((done) => {
    finish = done
  })
  const save = async (pick: SignPick | null) => {
    picks.push(pick)
    if (picks.length === 1) await first
  }
  const draw = (busy: boolean) =>
    act(async () =>
      root.render(
        <SignField
          project={project}
          busy={busy}
          onPick={save}
          onFindAgain={() => {}}
        />
      )
    )
  const click = (name: string) =>
    act(async () => {
      document
        .querySelector<HTMLElement>(`button[aria-label="${name}"]`)!
        .click()
    })
  const press = (key: string) =>
    act(async () => {
      document
        .querySelector('[aria-label="Search icons"]')!
        .dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
    })
  try {
    await draw(false)
    await click("Change the Project's sign")
    await click("terminal")
    await draw(true)
    await click("globe")
    await press("ArrowRight")
    await press("Enter")
    expect(picks).toEqual([{ icon: "terminal" }])
    await act(async () => finish())
    expect(picks).toEqual([
      { icon: "terminal" },
      { icon: "globe" },
      { icon: "book-open" },
    ])
  } finally {
    await act(async () => root.unmount())
    document.body.replaceChildren()
  }
})

test("returning to the previous machine icon while the next saves still writes the last pick", async () => {
  const { MachinePicker } = await import("./MachinePicker")
  await loadIcons()
  const picks: string[] = []
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  try {
    await act(async () =>
      root.render(
        <MachinePicker
          named={{ name: "arc", icon: "server" }}
          about="arc"
          taken={new Map()}
          onName={() => {}}
          onIcon={(icon) => picks.push(icon)}
        />
      )
    )
    const name = document.querySelector<HTMLInputElement>(
      '[aria-label="Machine name"]'
    )!
    name.focus()
    const click = (icon: string) =>
      act(async () => {
        document
          .querySelector<HTMLElement>(`button[aria-label="${icon}"]`)!
          .click()
      })
    await click("laptop")
    expect(document.activeElement?.getAttribute("aria-label")).toBe(
      "Search icons"
    )
    for (const key of ["ArrowRight", "Enter"])
      await act(async () => {
        document.activeElement!.dispatchEvent(
          new KeyboardEvent("keydown", { key, bubbles: true })
        )
      })
    await click("server")
    expect(picks).toEqual(["laptop", "desktop", "server"])
  } finally {
    await act(async () => root.unmount())
    document.body.replaceChildren()
  }
})
