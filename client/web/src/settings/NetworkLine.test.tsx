// @vitest-environment happy-dom
import type { Engine } from "@banda/contract"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import { NetworkLine } from "./NetworkLine"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function machine() {
  const stop = vi.fn()
  const stream = vi
    .fn<typeof Engine.prototype.stream<"network.unmet">>()
    .mockReturnValue(stop)
  return { home: { stream } as unknown as Engine, stream, stop }
}

test("open rows share their own engine's list until the last row closes (#2883)", async () => {
  const a = machine()
  const b = machine()
  const pane = document.createElement("div")
  const root = createRoot(pane)
  const show = (home: Engine, ...keys: string[]) =>
    act(async () =>
      root.render(
        keys.map((key) => (
          <NetworkLine
            key={key}
            home={home}
            name={key}
            hostKey={key}
            dataKey={key}
          />
        ))
      )
    )
  const line = (key: string) =>
    pane.querySelector(`[data-key="${key}"]`)?.textContent
  const away = { host_key: "mac", since: Date.now(), why: "No answer." }
  try {
    await show(a.home, "arc", "mac")
    expect(a.stream).toHaveBeenCalledTimes(1)
    const [, method, , say] = a.stream.mock.calls[0]!
    expect(method).toBe("network.unmet")
    await act(async () => say([away]))
    expect(line("mac")).toContain(away.why)
    expect(line("arc")).toBeUndefined()
    await show(a.home, "arc")
    expect(a.stop).not.toHaveBeenCalled()
    await show(a.home, "arc", "mac")
    expect(pane.textContent).toContain(away.why)
    expect(a.stream).toHaveBeenCalledTimes(1)
    await act(async () => say([{ ...away, host_key: "arc" }]))
    expect(line("arc")).toContain(away.why)
    expect(line("mac")).toBeUndefined()
    await show(b.home, "arc")
    expect(a.stop).toHaveBeenCalledTimes(1)
    expect(pane.textContent).toBe("")
    const [, , , tell, finish] = b.stream.mock.calls[0]!
    await act(async () => tell([{ ...away, host_key: "arc" }]))
    expect(pane.textContent).toContain(away.why)
    await act(async () => finish())
    expect(pane.textContent).toBe("")
    await show(a.home, "arc")
    expect(a.stream).toHaveBeenCalledTimes(2)
    expect(pane.textContent).toBe("")
  } finally {
    await act(async () => root.unmount())
  }
  expect(a.stop).toHaveBeenCalledTimes(2)
})
