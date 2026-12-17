// @vitest-environment happy-dom
/**
 * The Sharing section (ADR 0039): where the engine refuses to say what was
 * sent, as it does a viewer, the page says the refusal and no list of
 * what was sent.
 */
import { type Engine, Refused } from "@banda/contract"
import type { Shared } from "@banda/contract/sharing"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test } from "vitest"
import type { SectionProps } from "@banda/ui/settings"
import { SharingSettings } from "./SharingSettings"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const NOTHING: Shared = {
  id: null,
  never: null,
  sent: [],
  problems: false,
  usage: false,
}

/** What a test drew: unmounted after it, as what is left of one would run
 * with the test's page gone (#4030). */
const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
})

/** The section's text, as `sharing.state` answers `state`. */
async function says(state: () => Shared): Promise<string> {
  const engine = { call: async () => state() } as unknown as Engine
  const props = { engine } as SectionProps
  const host = document.body.appendChild(document.createElement("div"))
  const root = createRoot(host)
  roots.push(root)
  await act(async () => root.render(<SharingSettings {...props} />))
  return host.textContent
}

test("says nothing was sent only where the engine says so", async () => {
  expect(await says(() => NOTHING)).toContain("Nothing sent.")

  const message = "A viewer of this machine reads, and changes nothing."
  const refused = await says(() => {
    throw new Refused({ code: "forbidden", message })
  })
  expect(refused).toContain(message)
  expect(refused).not.toContain("Sent by Banda")
})
