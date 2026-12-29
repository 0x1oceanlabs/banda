// @vitest-environment happy-dom
import { act, type ReactElement } from "react"
import { createRoot } from "react-dom/client"
import { expect, test } from "vitest"
import { KeysHeldContext } from "../hooks/use-key-return"
import { BehindContext } from "./keeps-keys"
import { ContextMenu, ContextMenuContent } from "./context-menu"
import { DropdownMenu, DropdownMenuContent } from "./dropdown-menu"
import { Popover, PopoverContent } from "./popover"

/** Each popup of Banda UI that takes the keys, open or not. */
const POPUPS: Record<
  string,
  (open: boolean, said?: (open: boolean) => void) => ReactElement
> = {
  popover: (open, said) => (
    <Popover open={open} onOpenChange={said}>
      <PopoverContent>here</PopoverContent>
    </Popover>
  ),
  "a popover that stays on the page": (open, said) => (
    <Popover open={open} onOpenChange={said}>
      <PopoverContent keepMounted>here</PopoverContent>
    </Popover>
  ),
  "dropdown menu": (open, said) => (
    <DropdownMenu open={open} onOpenChange={said}>
      <DropdownMenuContent>here</DropdownMenuContent>
    </DropdownMenu>
  ),
  "context menu": (open, said) => (
    <ContextMenu open={open} onOpenChange={said}>
      <ContextMenuContent>here</ContextMenuContent>
    </ContextMenu>
  ),
}

test.each(Object.entries(POPUPS))(
  "%s says that it is open, and that it closed (#5228)",
  async (_, popup) => {
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
    let open = 0
    const keys = {
      held: () => false,
      subscribe: () => () => {},
      returnTo: () => null,
      popup: () => {
        open++
        return () => void open--
      },
    }
    const root = createRoot(
      document.body.appendChild(document.createElement("div"))
    )
    const draw = (shown: boolean) =>
      act(async () =>
        root.render(
          <KeysHeldContext value={keys}>{popup(shown)}</KeysHeldContext>
        )
      )
    await draw(false)
    expect(open).toBe(0)
    await draw(true)
    expect(open).toBe(1)
    await draw(false)
    expect(open).toBe(0)
    await act(async () => root.unmount())
  }
)

test.each(Object.entries(POPUPS))(
  "%s closes as its Pane gives way to another, out of sight at once (#5794)",
  async (_, popup) => {
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
    const said: boolean[] = []
    const root = createRoot(
      document.body.appendChild(document.createElement("div"))
    )
    const draw = (behind: boolean) =>
      act(async () =>
        root.render(
          <BehindContext value={behind}>
            {popup(true, (open) => void said.push(open))}
          </BehindContext>
        )
      )
    await draw(false)
    expect(said).toEqual([])
    await draw(true)
    expect(said).toEqual([false])
    expect(
      document.querySelector('[style*="visibility: hidden"]')?.textContent
    ).toContain("here")
    await act(async () => root.unmount())
  }
)
