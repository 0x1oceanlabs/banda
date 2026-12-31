// @vitest-environment happy-dom
/**
 * The Top layer's one stack (ADR 0110, step 3): which part is on top,
 * what Esc takes away, and where the keys go back.
 */
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { type Shown, Stack } from "./stack"

let stack: Stack
let stop: () => void

/** An element in the page that can take the focus. */
function put(
  into: Element,
  tag: string,
  attributes: Record<string, string> = {}
): HTMLElement {
  const element = document.createElement(tag)
  element.tabIndex = -1
  for (const [name, value] of Object.entries(attributes))
    element.setAttribute(name, value)
  into.append(element)
  return element
}

/** The Pane in front: its tile, and the message box in it. */
function pane() {
  const tile = put(document.body, "section", {
    "data-tile": "t1",
    "data-focused": "true",
  })
  return { tile, message: put(tile, "div", { role: "textbox" }) }
}

/** A part of the Top layer on the page and on the stack, with the focus
 * in it when it takes the keys, as each takes them as it comes. */
function show(
  part: string,
  {
    layer = "top",
    keys = true,
    closes = true,
  }: Partial<Shown> & {
    closes?: boolean
  } = {}
) {
  const root = put(document.body, "div", { "data-top": part })
  const close = vi.fn()
  const hide = stack.show({ part, layer, keys, ...(closes && { close }) })
  if (keys) root.focus()
  return {
    root,
    close,
    // Gone from the stack, then from the page, as a part that fades is.
    hide,
    // Gone from the page first, as the Sheet is.
    drop: () => {
      root.remove()
      hide()
    },
  }
}

const esc = (on: EventTarget = document.body, init: KeyboardEventInit = {}) =>
  on.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Escape",
      bubbles: true,
      cancelable: true,
      ...init,
    })
  )

beforeEach(() => {
  stack = new Stack()
  stop = stack.follow()
})

afterEach(() => {
  stop()
  document.body.replaceChildren()
})

test("the part on top is the one on the highest layer, and on one layer the last that came", () => {
  expect(stack.onTop()).toBeUndefined()
  const sheet = show("sheet", { layer: "sheet" })
  show("drawer", { layer: "drawer" })
  show("peek", { layer: "peek", keys: false })
  expect(stack.onTop()?.part).toBe("sheet")
  show("menu")
  const asks = show("quit")
  expect(stack.onTop()?.part).toBe("quit")
  asks.hide()
  expect(stack.onTop()?.part).toBe("menu")
  sheet.hide()
  expect(stack.onTop()?.part).toBe("menu")
})

test("Esc takes away the part on top, one for each Esc: a menu over the Sheet over the Drawer goes first, then the Sheet, then the Drawer", () => {
  const drawer = show("drawer", { layer: "drawer" })
  const sheet = show("sheet", { layer: "sheet" })
  // A dialog of Banda UI closes on its own Esc and stops it: the stack
  // leaves what is under it alone, even were it to hear one.
  const menu = show("menu", { closes: false })
  esc()
  expect(sheet.close).not.toHaveBeenCalled()
  expect(drawer.close).not.toHaveBeenCalled()
  menu.hide()

  esc()
  expect(sheet.close).toHaveBeenCalledTimes(1)
  expect(drawer.close).not.toHaveBeenCalled()
  sheet.drop()

  esc()
  expect(drawer.close).toHaveBeenCalledTimes(1)
  drawer.hide()

  // With nothing over the Panes, an Esc is nobody's here.
  expect(esc()).toBe(true)
})

test("a part is taken away by its layer, as the Sheet under a menu, whatever lies over it; a layer with none, or one that closes only by itself, says so", () => {
  const sheet = show("sheet", { layer: "sheet" })
  const menu = show("menu")
  expect(stack.close("sheet")).toBe(true)
  expect(sheet.close).toHaveBeenCalledOnce()
  expect(menu.close).not.toHaveBeenCalled()
  expect(stack.close("drawer")).toBe(false)
  show("quit", { layer: "drawer", closes: false })
  expect(stack.close("drawer")).toBe(false)
})

test("an Esc is taken wherever the focus is, and so that nothing after the stack acts on it", () => {
  const { message } = pane()
  const peek = show("peek", { layer: "peek", keys: false })
  message.focus()
  expect(esc(message)).toBe(false)
  expect(peek.close).toHaveBeenCalledTimes(1)
})

test("only a whole-window Quick Look takes the Pane's Esc before the Pane (#4893)", () => {
  const { message } = pane()
  const keep = vi.fn((event: Event) => event.stopPropagation())
  message.addEventListener("keydown", keep)
  const peek = show("peek", { layer: "peek", keys: false })
  esc(message)
  expect(keep).toHaveBeenCalledOnce()
  peek.root.setAttribute("data-whole", "")
  // A scoped action like Stop also listens at the window, in capture.
  const action = vi.fn()
  window.addEventListener("keydown", action, true)
  esc(message)
  window.removeEventListener("keydown", action, true)
  expect(action).not.toHaveBeenCalled()
  expect(keep).toHaveBeenCalledOnce()
  expect(peek.close).toHaveBeenCalledOnce()

  // The field's own suggestions and composition come first. So do a
  // popup that leaves focus there and a higher part of the stack.
  message.setAttribute("aria-autocomplete", "list")
  esc(message)
  message.removeAttribute("aria-autocomplete")
  esc(message, { isComposing: true })
  const menu = put(document.body, "div", { role: "menu", "data-open": "" })
  esc(message)
  menu.remove()
  const sheet = show("sheet", { layer: "sheet" })
  esc(sheet.root)
  expect(sheet.close).toHaveBeenCalledOnce()
  expect(keep).toHaveBeenCalledTimes(4)
  expect(peek.close).toHaveBeenCalledOnce()
})

test("an Esc something keeps for itself never reaches the stack: a field stops it, and an input method composes with it", () => {
  const { message } = pane()
  const drawer = show("drawer", { layer: "drawer" })
  // A find bar, a menu of the composer, a Pane's own key: each stops it.
  const find = put(drawer.root, "input")
  find.addEventListener("keydown", (event) => event.stopPropagation())
  esc(find)
  expect(drawer.close).not.toHaveBeenCalled()
  esc(message, { isComposing: true })
  expect(drawer.close).not.toHaveBeenCalled()
  // The message box prevents every Esc and keeps none: the Drawer lifts.
  const box = put(drawer.root, "div", { role: "textbox" })
  box.addEventListener("keydown", (event) => event.preventDefault())
  esc(box)
  expect(drawer.close).toHaveBeenCalledTimes(1)
})

test("any other key is not the stack's", () => {
  const sheet = show("sheet", { layer: "sheet" })
  document.body.dispatchEvent(
    new KeyboardEvent("keydown", { key: "Enter", bubbles: true })
  )
  expect(sheet.close).not.toHaveBeenCalled()
})

test("as a part goes, the keys go back to the message box they were in", () => {
  const { message } = pane()
  message.focus()
  const sheet = show("sheet", { layer: "sheet" })
  expect(document.activeElement).toBe(sheet.root)
  sheet.drop()
  expect(document.activeElement).toBe(message)
})

test("a button pressed on the way, as the sidebar's gear, is not where the keys were", () => {
  const { message } = pane()
  message.focus()
  const sidebar = put(document.body, "aside", { "data-sidebar": "" })
  put(sidebar, "button").focus()
  show("sheet", { layer: "sheet" }).drop()
  expect(document.activeElement).toBe(message)
})

test("a field of the Sidebar is a place the keys stay", () => {
  pane().message.focus()
  const sidebar = put(document.body, "aside", { "data-sidebar": "" })
  const search = put(sidebar, "input")
  search.focus()
  show("menu", { closes: false }).hide()
  expect(document.activeElement).toBe(search)
})

test("with the place gone, the keys go to the tile of the Pane in front; with no Pane, they stay in the part as it fades", () => {
  const { tile, message } = pane()
  message.focus()
  const sheet = show("sheet", { layer: "sheet" })
  message.remove()
  sheet.drop()
  expect(document.activeElement).toBe(tile)

  // A tile under the dropped Drawer, on a workspace out of view, or out
  // of focus is not the Pane in front.
  tile.remove()
  put(document.body, "div", { inert: "" }).append(
    put(document.body, "section", { "data-tile": "t2", "data-focused": "true" })
  )
  put(document.body, "section", { "data-tile": "t3", "data-focused": "false" })
  const menu = show("menu", { closes: false })
  const field = put(menu.root, "input")
  field.focus()
  field.remove()
  menu.hide()
  expect(document.activeElement).toBe(menu.root)
})

test("the keys go back to the level now on top: a field of the Sheet under the menu, then the Pane", () => {
  const { message } = pane()
  message.focus()
  const sheet = show("sheet", { layer: "sheet" })
  const search = put(sheet.root, "input")
  search.focus()
  const menu = show("menu", { closes: false })
  put(menu.root, "input").focus()
  menu.hide()
  expect(document.activeElement).toBe(search)
  menu.root.remove()
  // The field gone, the Sheet itself has them.
  const again = show("menu", { closes: false })
  search.remove()
  again.hide()
  expect(document.activeElement).toBe(sheet.root)
  sheet.drop()
  expect(document.activeElement).toBe(message)
})

test("a part that goes as another comes gives the keys back first, so the next gives them to the same place", () => {
  const { message } = pane()
  message.focus()
  // The Banda menu's row opens the Settings: the menu goes, the Sheet
  // comes.
  const menu = show("menu", { closes: false })
  put(menu.root, "input").focus()
  menu.hide()
  const sheet = show("sheet", { layer: "sheet" })
  sheet.drop()
  expect(document.activeElement).toBe(message)
})

test("what took the focus meanwhile keeps it", () => {
  const { message } = pane()
  message.focus()
  const menu = show("menu", { closes: false })
  // A row opened a Pane, which took the focus.
  const opened = put(document.body, "section", { "data-tile": "t9" })
  opened.focus()
  menu.hide()
  expect(document.activeElement).toBe(opened)
})

test("Quick Look takes no keys: they stay where they were, and come back there when it goes with the focus in it", () => {
  const { message } = pane()
  message.focus()
  const peek = show("peek", { layer: "peek", keys: false })
  expect(document.activeElement).toBe(message)
  // A menu over it gives them back to the Pane, not to Quick Look.
  const menu = show("menu", { closes: false })
  menu.hide()
  expect(document.activeElement).toBe(message)
  // Pressed in, then closed: the focus is not left nowhere.
  put(peek.root, "button").focus()
  peek.drop()
  expect(document.activeElement).toBe(message)
})

test("under the open overview the tiles take no keys: it does", () => {
  pane().message.focus()
  const overview = put(document.body, "div", {
    "data-overview-state": "open",
  })
  overview.focus()
  show("sheet", { layer: "sheet" }).drop()
  expect(document.activeElement).toBe(overview)
})

/** Past the next draw. */
const drawn = () => new Promise((done) => setTimeout(done, 50))

/** The list of Tasks across the card, in a narrow window. */
const across = () =>
  put(put(document.body, "aside", { "data-across": "" }), "div", {
    role: "listbox",
  })

test("a popup or field returns to its opener, else the level now on top (#5043)", () => {
  const { tile, message } = pane()
  expect(stack.returnTo(message)).toBe(message)
  expect(stack.returnTo(null)).toBe(tile)
  const list = across()
  expect(stack.returnTo(null)).toBe(list)
  const overview = put(document.body, "div", { "data-overview-state": "open" })
  expect(stack.returnTo(null)).toBe(overview)
  const sheet = show("settings", { layer: "sheet" })
  const field = put(sheet.root, "input")
  expect(stack.returnTo(field)).toBe(field)
  tile.dataset.nextCard = ""
  expect(stack.returnTo(message)).toBe(sheet.root)
  expect(stack.returnTo(list)).toBe(sheet.root)
  const wide = put(document.body, "aside", { "data-sidebar": "" })
  const popup = put(document.body, "div", { "data-open": "", role: "dialog" })
  expect(stack.returnTo(wide)).toBe(wide)
  expect(stack.returnTo(popup)).toBe(popup)
  const menu = show("menu")
  expect(stack.returnTo(wide)).toBe(menu.root)
  menu.drop()
  expect(stack.returnTo(overview)).toBe(sheet.root)
  expect(stack.returnTo(null)).toBe(sheet.root)
  field.focus()
  expect(stack.returnTo(overview)).toBe(field)
  field.setAttribute("disabled", "")
  expect(stack.returnTo(overview)).toBe(sheet.root)
  sheet.drop()
  expect(stack.returnTo(null)).toBe(overview)
  overview.remove()
  expect(stack.returnTo(null)).toBe(list)
})

test("the list across the card has the keys the Panes under it had, or a button in the Bar, and keeps them where it has them already (#4823)", () => {
  const { message } = pane()
  message.focus()
  const list = across()
  stack.settle()
  expect(document.activeElement).toBe(list)
  put(document.body, "button").focus()
  stack.settle()
  expect(document.activeElement).toBe(list)
  const field = put(list, "input")
  field.focus()
  stack.settle()
  expect(document.activeElement).toBe(field)
})

test("a part that takes the keys keeps them as the list comes across the card under it, and gives them to the list as it goes (#4823)", () => {
  const { message } = pane()
  message.focus()
  const settings = show("sheet", { layer: "sheet" })
  const list = across()
  stack.settle()
  expect(document.activeElement).toBe(settings.root)
  settings.drop()
  expect(document.activeElement).toBe(list)
})

/** The Pane in front in the card, by its tile. */
const inCard = (id: string) =>
  put(put(document.body, "div", { "data-next-card": "" }), "section", {
    "data-tile": id,
    "data-selected": "true",
  })

test("the Pane in front in the card leaves the keys to Settings as the Person takes the list across it away; one they ask for takes them (#4838)", () => {
  pane().message.focus()
  inCard("t2")
  const settings = show("sheet", { layer: "sheet" })
  // With no list there, the Person goes to it.
  stack.seeAgain()
  expect(stack.held("t2")).toBe(false)
  const list = across()
  // A pick in the list, which goes for it.
  expect(stack.held("t2")).toBe(false)
  stack.seeAgain()
  list.parentElement?.remove()
  expect(stack.held("t2")).toBe(true)
  expect(stack.held("t3")).toBe(false)
  // A menu over it changes nothing as it goes.
  show("menu").drop()
  expect(stack.held("t2")).toBe(true)
  settings.drop()
  expect(stack.held("t2")).toBe(false)
  // With nothing over the card, it has the keys as the list goes.
  across()
  stack.seeAgain()
  expect(stack.held("t2")).toBe(false)
})

test("a field of the Sidebar keeps the keys as Settings goes, until a Pane has them again (#4838)", () => {
  const told = vi.fn()
  const stop = stack.subscribe(told)
  pane().message.focus()
  const tile = inCard("t2")
  const list = across()
  const settings = show("sheet", { layer: "sheet" })
  stack.seeAgain()
  // The window is made wide: the list stands beside the card.
  list.parentElement?.removeAttribute("data-across")
  const search = put(document.body, "input")
  search.focus()
  settings.drop()
  expect(document.activeElement).toBe(search)
  expect(stack.held("t2")).toBe(true)
  told.mockClear()
  tile.focus()
  expect(stack.held("t2")).toBe(false)
  expect(told).toHaveBeenCalled()
  // Settings opened now holds nothing.
  show("sheet", { layer: "sheet" })
  expect(stack.held("t2")).toBe(false)
  stop()
})

test("while the list stands across the card, keys that fall to nothing go to it, and not those that went elsewhere (#4838)", async () => {
  const list = across()
  const field = put(document.body, "input")
  const leave = stack.stand()
  expect(document.activeElement).toBe(list)
  field.focus()
  await drawn()
  expect(document.activeElement).toBe(field)
  field.blur()
  await drawn()
  expect(document.activeElement).toBe(list)
  // A dialog whose button rests while it works keeps them, and as it
  // goes they fall to the list.
  const dialog = put(document.body, "div", { role: "dialog", "data-open": "" })
  const button = put(dialog, "button")
  button.focus()
  button.blur()
  await drawn()
  expect(document.activeElement).toBe(dialog)
  dialog.removeAttribute("data-open")
  dialog.blur()
  await drawn()
  expect(document.activeElement).toBe(list)
  // Not once it goes, a fall just before it too.
  list.blur()
  leave()
  await drawn()
  expect(document.activeElement).toBe(document.body)
  field.focus()
  field.blur()
  await drawn()
  expect(document.activeElement).toBe(document.body)
})

test("the list that comes under Quick Look has the keys as Quick Look goes, so Esc closes it first (#4823)", () => {
  const { message } = pane()
  message.focus()
  const peek = show("peek", { layer: "peek", keys: false })
  const list = across()
  message.blur()
  stack.settle()
  expect(document.activeElement).toBe(document.body)
  peek.drop()
  expect(document.activeElement).toBe(list)
})

test("a dialog that is no part of the stack keeps the keys as the list comes; one that fades does not (#4823)", () => {
  const list = across()
  const dialog = put(document.body, "div", {
    role: "dialog",
    "data-open": "",
  })
  dialog.focus()
  stack.settle()
  expect(document.activeElement).toBe(dialog)
  dialog.removeAttribute("data-open")
  stack.settle()
  expect(document.activeElement).toBe(list)
})

test("the Drawer's own tile is the Drawer's, not the Pane in front", () => {
  const { message } = pane()
  message.focus()
  const drawer = show("drawer", { layer: "drawer" })
  const own = put(drawer.root, "section", {
    "data-tile": "d",
    "data-focused": "true",
  })
  const ask = put(own, "div", { role: "textbox" })
  ask.focus()
  // A menu over the Drawer gives them back to its message box.
  const menu = show("menu", { closes: false })
  menu.hide()
  expect(document.activeElement).toBe(ask)
  // A field gone when a popup closes: the Drawer takes the keys on its
  // own tile, even with a tile in front behind it (#5043).
  drawer.root.removeAttribute("tabindex")
  ask.remove()
  stack.returnTo(null)?.focus()
  expect(document.activeElement).toBe(own)
  // Lifted, it stays on the page, inert; the workspace has them again.
  drawer.root.setAttribute("inert", "")
  drawer.hide()
  expect(document.activeElement).toBe(message)
})

test("the caret comes back where it was in a text edited in place, though a field took the page's selection meanwhile", () => {
  const { message } = pane()
  const text = document.createTextNode("half a message")
  message.append(text)
  message.focus()
  document.getSelection()?.collapse(text, 7)
  // The Banda menu's field takes the focus, and the selection with it.
  const menu = show("menu", { closes: false })
  put(menu.root, "input").focus()
  document.getSelection()?.removeAllRanges()
  menu.hide()
  expect(document.activeElement).toBe(message)
  const caret = document.getSelection()?.getRangeAt(0)
  expect([caret?.startContainer, caret?.startOffset]).toEqual([text, 7])
})

test("a part the Person opens with the keys before a Pane ever had them holds them from the Pane drawn after it until they come back to a Pane (#4563)", async () => {
  const told = vi.fn()
  const stop = stack.subscribe(told)
  // Just after a start: Settings opens before the card is drawn.
  const sheet = show("sheet", { layer: "sheet" })
  expect(stack.held("t1")).toBe(true)
  // Quick Look over it takes no keys, and changes nothing.
  show("look", { keys: false }).hide()
  expect(stack.held("t1")).toBe(true)
  // Settings goes, and the keys go to the card's tile, drawn meanwhile:
  // nothing is held any more.
  const { tile } = pane()
  told.mockClear()
  sheet.drop()
  expect(document.activeElement).toBe(tile)
  expect(stack.held("t1")).toBe(false)
  expect(told).toHaveBeenCalled()
  await Promise.resolve()
  // A Pane had the keys: Settings opened now holds nothing, so a Pane the
  // Person asks for, as the Task "Ask an Agent" starts, takes them.
  show("sheet", { layer: "sheet" })
  expect(stack.held("t1")).toBe(false)
  stop()
})

test("a part that comes in the place of one that held the keys holds them on: Settings chosen in a Banda menu older than the card (#4575)", () => {
  const menu = show("menu", { closes: false })
  const { tile, message } = pane()
  menu.drop()
  expect(document.activeElement).toBe(tile)
  // In the same turn, before the Pane draws that it may take them.
  const sheet = show("sheet", { layer: "sheet" })
  expect(stack.held("t1")).toBe(true)
  // One the Person asks for from there takes them.
  expect(stack.held("t2")).toBe(false)
  const told = vi.fn()
  const stop = stack.subscribe(told)
  message.focus()
  expect(stack.held("t1")).toBe(false)
  expect(told).toHaveBeenCalled()
  sheet.hide()
  stop()
})

test("the keys gone from Settings to a field of the Sidebar stay held from the card until a Pane has them (#4563)", () => {
  const sidebar = put(document.body, "aside", { "data-sidebar": "" })
  const search = put(sidebar, "input")
  const sheet = show("sheet", { layer: "sheet" })
  search.focus()
  sheet.drop()
  expect(document.activeElement).toBe(search)
  expect(stack.held("t1")).toBe(true)
  pane().message.focus()
  expect(stack.held("t1")).toBe(false)
})

test("the Drawer, which shows with the keys at a start, holds nothing from the Panes (#4563)", () => {
  show("drawer", { layer: "drawer" })
  expect(stack.held("t1")).toBe(false)
})

test("a popup opened before a Pane ever had the keys holds them until it closes, with the focus nowhere too; opened later it holds nothing (#5228)", async () => {
  // The small Inbox, its list not there yet: no focus of its own.
  const closed = stack.popup()
  expect(stack.held("t1")).toBe(true)
  // Drawn under it, it leaves them; one asked for by a key takes them.
  const { tile, message } = pane()
  expect(stack.held("t1")).toBe(true)
  tile.inert = true
  expect(stack.held("t2")).toBe(false)
  tile.inert = false
  // A menu of a card in it comes and goes.
  stack.popup()()
  expect(stack.held("t1")).toBe(true)
  const told = vi.fn()
  stack.subscribe(told)
  closed()
  await Promise.resolve()
  expect(told).toHaveBeenCalled()
  expect(stack.held("t1")).toBe(false)
  // It is over: a field elsewhere holds them from none asked for.
  put(document.body, "input").focus()
  expect(stack.held("t2")).toBe(false)
  message.focus()
  stack.popup()
  expect(stack.held("t1")).toBe(false)
})

test("where a popup leads at a start keeps the keys from the Pane drawn under it, not from one asked for there (#5228)", () => {
  const list = put(document.body, "div", { role: "listbox" })
  const popup = put(document.body, "div", { role: "dialog" })
  const closed = stack.popup()
  const { tile } = pane()
  expect(stack.held("t1")).toBe(true)
  popup.focus()
  popup.setAttribute("data-closed", "")
  closed()
  // The focus is in what fades, then nowhere: the Pane has them.
  expect(stack.held("t1")).toBe(false)
  popup.remove()
  expect(stack.held("t1")).toBe(false)
  for (const at of [list, put(document.body, "button")]) {
    at.focus()
    expect(stack.held("t1")).toBe(true)
    expect(stack.held("t2")).toBe(false)
  }
  tile.focus()
  list.focus()
  expect(stack.held("t1")).toBe(false)
  // Nor once it is only seen again, long after.
  const settings = show("sheet", { layer: "sheet" })
  across()
  stack.seeAgain()
  list.focus()
  settings.drop()
  expect(stack.held("t1")).toBe(false)
})
