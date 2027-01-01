// @vitest-environment happy-dom
/**
 * A module the menu was not written for, through the menu as the Window
 * draws it (ADR 0022, decision 4): its rows among the Actions, found by
 * their words; the source one leads to, gone into and come back from; and
 * nothing drawn of it while the menu is shut.
 */
import type { Engine } from "@banda/contract"
import type { FindProps, MenuRow, Source, WindowApi } from "@banda/ui/module"
import { act, useLayoutEffect, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { ADD_BRANCH, sourceBranch } from "./add"
import { BandaMenu } from "./BandaMenu"
import { chipsOf, type Opening, openingAt, openingOf } from "./menu"

const say = vi.hoisted(() => ({ found: (() => {}) as FindProps["found"] }))
const drawn = vi.hoisted(() => ({ lamps: 0, bulbs: 0 }))
const ran = vi.hoisted(() => vi.fn())
const shut = vi.hoisted(() => vi.fn())
const took = vi.hoisted(() => vi.fn(async () => "Bound"))

/** A source that says `rows`, whatever is typed, and counts its drawings. */
const saying = (
  id: keyof typeof drawn,
  label: string,
  rows: readonly MenuRow[]
): Source => ({
  id,
  label,
  sift: 3,
  Find: function Find({ found }: FindProps) {
    useLayoutEffect(() => {
      drawn[id]++
      found(rows)
    }, [found])
    return null
  },
})
const bulbs = saying("bulbs", "Bulbs", [
  {
    id: "bulbs.warm",
    title: "Warm",
    chosen: true,
    verb: "Use",
    run: () => ran("warm"),
    acts: [{ title: "Bind", takes: { asks: "Press a key", take: took } }],
  },
  { id: "bulbs.cold", title: "Cold", words: ["blue"], run: () => ran("cold") },
])
const lampRows: MenuRow[] = [
  {
    id: "lamps.pick",
    title: "Lamp",
    aside: "Warm now",
    inside: bulbs,
    acts: [
      { title: "Brighten", run: () => ran("bright") },
      { title: "Dim it", here: async () => "Dimmed" },
    ],
  },
]
const lamps: Source = {
  ...saying("lamps", "Actions", lampRows),
  route: (route) => (route === "lamps" ? lamps : undefined),
}

/** A source that answers when the test says so. */
const slow: Source = {
  id: "slow",
  label: "Slow",
  Find: function Find({ words, found }: FindProps) {
    useLayoutEffect(() => {
      say.found = found
      found([], words !== "")
    }, [words, found])
    return null
  },
}

/** A Question looked into: its answers have numbers, and answering goes back. */
const sent = vi.fn<(id: string) => Promise<void>>(async () => {})
const unsent = vi.fn()
const answer = (id: string, number?: number): MenuRow => ({
  id,
  number,
  title: id,
  byHand: true,
  unsent,
  verb: "Answer",
  here: async () => {
    await sent(id)
    return { did: `Answered: ${id}`, back: true }
  },
})
const question: Source = {
  id: "question",
  label: "Fix the login",
  numbered: true,
  Find: function Find({ found }: FindProps) {
    useLayoutEffect(
      () =>
        found([answer("Yes", 1), answer("No", 2)], false, {
          head: "Merge it?",
          placeholder: "Find an answer",
        }),
      [found]
    )
    return null
  },
}
const asks = [{ kind: "inside", id: "question", source: question } as const]
/** One that takes own words: a number is written, and chooses alone. */
const open: Source = {
  ...question,
  id: "open",
  Find: function Find({ words, found }: FindProps) {
    useLayoutEffect(() => {
      const own = words.length > 1
      const rows = own
        ? [{ ...answer(words), byHand: undefined } as MenuRow]
        : [answer("Yes", 1), answer("No", 2)]
      found(rows, false, { typed: true })
    }, [words, found])
    return null
  },
}
/** Two of which one is in force, and a switch, each set in place. */
const lit = vi.hoisted(() => ({
  set: (() => {}) as (title: string) => void,
  turned: vi.fn(),
}))
const lights: Source = {
  id: "lights",
  label: "Lights",
  sift: Infinity,
  Find: function Find({ found }: FindProps) {
    const [now, setNow] = useState("Dim")
    const [on, setOn] = useState(false)
    useLayoutEffect(() => {
      lit.set = setNow
      found([
        ...["Bright", "Dim"].map((title): MenuRow => ({
          id: `lights.${title}`,
          title,
          chosen: title === now,
          verb: "Use",
          here: async () => {
            setNow(title)
            return `${title} now`
          },
        })),
        {
          id: "lights.night",
          title: "All night",
          on,
          here: async () => {
            lit.turned(!on)
            setOn(!on)
            return on ? "Off at night" : "On all night"
          },
        },
      ])
    }, [found, now, on])
    return null
  },
}
const chosen = () =>
  document.querySelector("[role=option][aria-selected=true]")?.textContent

const told = vi.hoisted(() => vi.fn())
vi.mock("@banda/ui/components/sonner", async (real) => ({
  ...(await real<typeof import("@banda/ui/components/sonner")>()),
  toast: { error: told },
}))
vi.mock("../registry", async (real) => ({
  ...(await real<typeof import("../registry")>()),
  get sources() {
    return [{ source: lamps, module: { id: "lamps" } }]
  },
}))
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const waits = () => new Promise<unknown>(() => {})
const asked = vi.fn<(method: string) => Promise<unknown>>(waits)
const added = vi.fn(waits)
const engine = { call: asked, command: added } as unknown as Engine
let root: Root

beforeEach(() => {
  localStorage.clear()
  ran.mockClear()
  shut.mockClear()
  asked.mockReset().mockImplementation(waits)
  added.mockClear()
  sent.mockReset().mockResolvedValue()
  Object.assign(drawn, { lamps: 0, bulbs: 0 })
  root = createRoot(document.body.appendChild(document.createElement("div")))
})
afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const show = (opening: Opening | null) =>
  act(async () =>
    root.render(
      <BandaMenu
        opening={opening}
        onClose={shut}
        onChoose={(row) =>
          row.kind === "found" && row.row.run?.({} as WindowApi)
        }
        onAdded={() => {}}
        engine={engine}
        modules={[]}
        projects={[]}
      />
    )
  )
const field = () => document.querySelector<HTMLInputElement>("[role=combobox]")!
const press = (key: string, on = field(), more: KeyboardEventInit = {}) =>
  act(async () => {
    on.dispatchEvent(
      new KeyboardEvent("keydown", { key, code: key, bubbles: true, ...more })
    )
  })
const type = (words: string, on = field()) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )!.set!.call(on, words)
    on.dispatchEvent(new Event("input", { bubbles: true }))
  })
const status = () =>
  document.querySelector("[role=status]")?.textContent ?? undefined
const rows = () =>
  [...document.querySelectorAll("[role=option]")].map((row) => row.textContent)

test("its row is found among the Actions, leads inside, and ⌫ comes back", async () => {
  await show(openingAt())
  await type("lam")
  expect(rows()).toEqual(["LampWarm now"])
  await press("Enter")
  expect(rows()).toEqual(["Warm", "Cold"])
  expect(document.body.textContent).toContain("Bulbs")
  expect(document.body.textContent).toContain("Use")
  // Found by a word it does not show.
  await type("blue")
  expect(rows()).toEqual(["Cold"])
  await press("Enter")
  expect(ran).toHaveBeenCalledExactlyOnceWith("cold")
  await type("")
  await press("Backspace")
  await type("lam")
  expect(rows()).toEqual(["LampWarm now"])
})

test("→ looks inside from the end of the words, ← comes back; Esc clears the words, goes back, then lets the menu shut", async () => {
  await show(openingAt())
  await type("lam")
  field().setSelectionRange(0, 0)
  await press("ArrowRight")
  expect(rows()).toEqual(["LampWarm now"])
  field().setSelectionRange(3, 3)
  await press("ArrowRight")
  expect(rows()).toEqual(["Warm", "Cold"])
  await press("ArrowLeft")
  await type("lam")
  await press("ArrowRight")
  await type("co")
  await press("Escape")
  expect(field().value).toBe("")
  expect(rows()).toEqual(["Warm", "Cold"])
  expect(shut).not.toHaveBeenCalled()
  await press("Escape")
  await type("lam")
  expect(rows()).toEqual(["LampWarm now"])
  await press("Escape")
  expect(shut).not.toHaveBeenCalled()
  await press("Escape")
  expect(shut).toHaveBeenCalledOnce()
})

test("→ looks into what an act of the row leads to, where Enter does something else", async () => {
  lampRows.push({
    id: "lamps.desk",
    title: "Desk",
    run: () => ran("desk"),
    acts: [{ title: "Look inside", inside: bulbs }],
  })
  await show(openingAt())
  await type("desk")
  await press("ArrowRight")
  expect(rows()).toEqual(["Warm", "Cold"])
  await press("ArrowLeft")
  await type("desk")
  await press("Enter")
  expect(ran).toHaveBeenCalledExactlyOnceWith("desk")
  lampRows.pop()
})

test("opened at a source alone, the field says what it searches", async () => {
  await show(openingAt({ ...bulbs, placeholder: "Search bulbs" }))
  expect(field().placeholder).toBe("Search bulbs")
})

test("opened inside a source, Esc shuts it there; ⌫ still goes up", async () => {
  const path = [{ kind: "inside", id: "bulbs", source: bulbs } as const]
  await show({ ...openingAt(), path })
  await press("Escape")
  expect(shut).toHaveBeenCalledOnce()
})

test("Tab's list finds an act by its words, and Enter does it", async () => {
  await show(openingAt())
  await type("lam")
  await press("Tab")
  const find = document.querySelector<HTMLInputElement>(
    "[aria-label='Search actions']"
  )!
  expect(document.activeElement).toBe(find)
  await type("dim", find)
  const acts = document.querySelector("[aria-label=Actions]")!
  expect(acts.textContent).toBe("Dim it")
  await press("Enter", find)
  expect(document.activeElement).toBe(field())
  expect(status()).toBe("Dimmed")
})

test("Tab's list stays on its row, though the row leaves the menu under it", async () => {
  const path = [{ kind: "inside", id: "slow", source: slow } as const]
  await show({ ...openingAt(), path })
  const row = (id: string): MenuRow => ({
    id,
    title: id,
    run: () => ran(id),
    acts: [{ title: "Stop", run: () => ran(`stop ${id}`) }],
  })
  await act(async () => say.found([row("a"), row("b")]))
  await press("Tab")
  await act(async () => say.found([row("b")]))
  const find = document.querySelector<HTMLInputElement>(
    "[aria-label='Search actions']"
  )!
  expect(document.activeElement).toBe(find)
  await press("Enter", find)
  expect(ran).toHaveBeenCalledExactlyOnceWith("stop a")
})

test("the foot says and does what Enter does, in Tab's list too", async () => {
  await show(openingAt())
  await type("lam")
  await press("Tab")
  const find = document.querySelector<HTMLInputElement>(
    "[aria-label='Search actions']"
  )!
  await type("dim", find)
  const foot = () =>
    [...document.querySelectorAll("button")].find((one) =>
      one.textContent?.startsWith("Dim it")
    )
  await act(async () => foot()?.click())
  expect(status()).toBe("Dimmed")
  expect(foot()).toBeUndefined()
})

test("going back while an act waits for a key stops the wait", async () => {
  await show(openingAt())
  await type("lam")
  await press("Enter")
  await press("Tab")
  await press("Enter", document.activeElement as HTMLInputElement)
  expect(field().placeholder).toBe("Press a key")
  await act(async () =>
    document.querySelector<HTMLElement>("[aria-label^='Back from']")!.click()
  )
  expect(field().placeholder).toBe("Search or do anything")
  await press("k")
  expect(took).not.toHaveBeenCalled()
})

test("Tab with no row to act on opens nothing, and no list later", async () => {
  await show(openingAt())
  await type("zzz")
  await press("Tab")
  await type("lam")
  expect(document.querySelector("[aria-label='Search actions']")).toBeNull()
  expect(document.activeElement).toBe(field())
})

test("Esc while a folder is looked at takes it back: nothing is added and nothing asked", async () => {
  let say!: (foreign: unknown) => void
  asked.mockImplementation((method) =>
    method === "projects.foreign"
      ? new Promise((resolve) => (say = resolve))
      : waits()
  )
  const ways = sourceBranch("folder")
  await show({ ...openingAt(), path: [ADD_BRANCH, ways], words: "~/work" })
  await press("Enter")
  await press("Escape")
  await act(async () => say({ foreign: false, why: [] }))
  expect(added).not.toHaveBeenCalled()
  expect(field().value).toBe("~/")
})

test("a folder let go by Esc holds up no other, and its late refusal is not said", async () => {
  const ends: ((error: Error) => void)[] = []
  asked.mockImplementation((method) =>
    method === "projects.foreign"
      ? new Promise((_, refuse) => ends.push(refuse))
      : waits()
  )
  const path = [ADD_BRANCH, sourceBranch("folder")]
  await show({ ...openingAt(), path, words: "~/wrong" })
  await press("Enter")
  expect(status()).toBe("Looking at the folder…")
  await press("Escape")
  expect(status()).toBeUndefined()
  await type("~/right")
  await press("Enter")
  expect(ends).toHaveLength(2)
  await act(async () => ends[0]!(new Error("too late")))
  expect(status()).toBe("Looking at the folder…")
  await act(async () => ends[1]!(new Error("no such folder")))
  expect(status()).toBe("Something went wrong. Try again.")
  await press("Escape")
  expect(status()).toBeUndefined()
})

test("a backup file let go by Esc is no longer said to open", async () => {
  const entry = { name: "Work.banda", path: "/home/r/Work.banda", size: 1 }
  asked.mockImplementation((method) =>
    method === "projects.browse"
      ? Promise.resolve({ parent: "/home/r", exists: true, entries: [entry] })
      : waits()
  )
  await show({
    ...openingAt(),
    path: [ADD_BRANCH, sourceBranch("file")],
    words: "~/",
  })
  await type("~/Work.banda")
  await press("Enter")
  expect(asked.mock.calls.map(([method]) => method)).toContain(
    "projects.sealed_to"
  )
  expect(status()).toBe("Opening the file…")
  await press("Escape")
  expect(status()).toBeUndefined()
})

test("a refusal stays with its step", async () => {
  asked.mockImplementation((method) =>
    method === "projects.foreign"
      ? Promise.resolve({ foreign: false, why: [] })
      : waits()
  )
  added.mockImplementationOnce(() => Promise.reject(new Error("not this one")))
  const path = [ADD_BRANCH, sourceBranch("folder")]
  await show({ ...openingAt(), path, words: "~/work" })
  await press("Enter")
  expect(status()).toBe("Something went wrong. Try again.")
  await press("Escape")
  expect(status()).toBeUndefined()
})

test("a Project made on another machine says which at its step", () => {
  const arc = { host: "arc", name: "arc", icon: "laptop", about: "" } as const
  expect(chipsOf([ADD_BRANCH, sourceBranch("new", arc)]).at(-1)).toBe(
    "New Project on arc"
  )
})

test("it says nothing is there only once the source has answered", async () => {
  const path = [{ kind: "inside", id: "slow", source: slow } as const]
  await show({ ...openingAt(), path })
  await type("main")
  const none = "Nothing here by that name"
  expect(document.body.textContent).not.toContain(none)
  await act(async () => say.found([]))
  expect(document.body.textContent).toContain(none)
})

test("`banda menu` opens it alone by the route it says; any, by `find.`", async () => {
  await show(openingOf("lamps", [], [lamps]))
  expect(rows()).toEqual(["LampWarm now"])
  // Over a menu that is open already, as an Agent's `banda menu` may be.
  await show(openingAt())
  await show({
    ...openingAt(),
    path: [{ kind: "inside", id: "bulbs", source: bulbs }],
  })
  expect(rows()).toEqual(["Warm", "Cold"])
  const waits = { ...lamps, route: undefined }
  expect(openingOf("lamps", [], [waits])).toMatchObject({ words: "lamps" })
  expect(openingOf("find.lamps", [], [waits]).path).toHaveLength(1)
})

test("it is drawn only while the menu is open, and what it leads to only inside it", async () => {
  await show(null)
  expect(drawn).toEqual({ lamps: 0, bulbs: 0 })
  await show(openingAt())
  expect(drawn).toEqual({ lamps: 1, bulbs: 0 })
})

test("a Question's answer is sent only once moved to or its number pressed; then the menu steps back and says it", async () => {
  await show({ ...openingAt(), path: asks })
  expect(document.body.textContent).toContain("Merge it?")
  expect(field().placeholder).toBe("Find an answer")
  expect(chosen()).toBeUndefined()
  await press("Enter")
  await press("Enter")
  expect(sent).not.toHaveBeenCalled()
  await press("2")
  expect(chosen()).toBe("2No")
  expect(field().value).toBe("")
  expect(sent).not.toHaveBeenCalled()
  await press("ArrowUp")
  expect(chosen()).toBe("1Yes")
  await press("Enter")
  expect(sent).toHaveBeenCalledExactlyOnceWith("Yes")
  expect(status()).toBe("Answered: Yes")
  expect(document.body.textContent).not.toContain("Merge it?")
  expect(field().placeholder).toBe("Search or do anything")
})

test("where own words answer, a number is written: alone it chooses, and with more it is those words", async () => {
  await show({
    ...openingAt(),
    path: [{ kind: "inside", id: "open", source: open }],
  })
  await type("2")
  expect(chosen()).toBe("2No")
  await press("ArrowUp")
  expect(chosen()).toBe("1Yes")
  await type("")
  expect(chosen()).toBeUndefined()
  await type("2 ")
  expect(chosen()).toBe("2No")
  await type("2 days")
  await press("Enter")
  expect(sent).toHaveBeenCalledExactlyOnceWith("2 days")
})

test("Enter held down sends once, and does nothing where the menu went back to", async () => {
  await show({ ...openingAt(), path: asks })
  await press("1")
  await press("Enter")
  await press("Enter", field(), { repeat: true })
  expect(sent).toHaveBeenCalledOnce()
  expect(ran).not.toHaveBeenCalled()
  expect(status()).toBe("Answered: Yes")
})

test("an answer on its way is sent once, and one refused keeps the Question", async () => {
  let refuse!: (error: Error) => void
  sent.mockImplementation(() => new Promise((_, no) => (refuse = no)))
  await show({ ...openingAt(), path: asks })
  await press("1")
  await press("Enter")
  await press("Enter")
  expect(sent).toHaveBeenCalledOnce()
  await act(async () => refuse(new Error("no")))
  expect(status()).toBeTruthy()
  expect(document.body.textContent).toContain("Merge it?")
})

test("an answer that lands after the Person stepped back takes them no further", async () => {
  let land!: () => void
  sent.mockImplementation(() => new Promise((done) => (land = done)))
  const path = [
    { kind: "inside", id: "bulbs", source: bulbs } as const,
    ...asks,
  ]
  await show({ ...openingAt(), path })
  await press("1")
  await press("Enter")
  await press("Backspace")
  expect(rows()).toEqual(["Warm", "Cold"])
  await act(async () => land())
  expect(rows()).toEqual(["Warm", "Cold"])
})

test("an act of the same name on another row is not taken for the first pressed twice", async () => {
  let land!: () => void
  sent.mockImplementationOnce(() => new Promise((done) => (land = done)))
  const path = [
    { kind: "inside", id: "bulbs", source: bulbs } as const,
    ...asks,
  ]
  await show({ ...openingAt(), path })
  await press("1")
  await press("Enter")
  await press("Backspace")
  const other = [{ ...answer("Yes"), id: "other", byHand: undefined }]
  lampRows.push(...(other as MenuRow[]))
  await press("Backspace")
  await type("yes")
  await press("Enter")
  expect(status()).toBe("“Yes” is still on its way")
  await act(async () => land())
  lampRows.pop()
})

test("a row that waits for a key waits on, though an act before it ends meanwhile", async () => {
  let land!: () => void
  const slowly = () =>
    new Promise<string>((done) => (land = () => done("Done")))
  lampRows.push({ id: "lamps.slow", title: "Slowly", here: slowly })
  await show(openingAt())
  await type("slowly")
  await press("Enter")
  await type("")
  await type("lam")
  await press("Enter")
  await press("Tab")
  await press(
    "Enter",
    document.querySelector<HTMLInputElement>("[aria-label='Search actions']")!
  )
  expect(field().placeholder).toBe("Press a key")
  await act(async () => land())
  expect(field().placeholder).toBe("Press a key")
  lampRows.pop()
})

test("an answer refused after a step back is told by its name; another act meanwhile says what it waits for", async () => {
  told.mockClear()
  let refuse!: (error: Error) => void
  sent.mockImplementation(() => new Promise((_, no) => (refuse = no)))
  const path = [
    { kind: "inside", id: "lamps", source: lamps } as const,
    ...asks,
  ]
  await show({ ...openingAt(), path })
  await press("1")
  await press("Enter")
  await press("Backspace")
  await press("Tab")
  await press("ArrowDown")
  await press("Enter")
  expect(status()).toBe("“Yes” is still on its way")
  await act(async () => refuse(new Error("no")))
  expect(told).toHaveBeenCalledOnce()
  expect(status()).toBeUndefined()
})

/** One whose words are kept, with a list a pick leads back into it from. */
const draft = (color: string): Source => {
  const colors = (): Source => {
    const into = (title: string): MenuRow => ({
      id: `draft.${title}`,
      title,
      inside: draft(title),
    })
    const picks = [into("Red"), into("Blue")]
    return {
      id: "draft.colors",
      label: "Colors",
      sift: Infinity,
      Find: function Find({ found }: FindProps) {
        useLayoutEffect(() => found(picks), [found])
        return null
      },
    }
  }
  return {
    id: "draft",
    label: "Draft",
    words: "",
    Find: function Find({ found }: FindProps) {
      useLayoutEffect(() => {
        const row = { id: "draft.color", title: `Color ${color}` }
        found([{ ...row, inside: colors() }], false, { typed: true })
      }, [found])
      return null
    },
  }
}

test("words a source keeps are there after a list, and go along on the way back; a pick changes what led to it", async () => {
  lampRows.push({ id: "draft", title: "Paint", inside: draft("Red") })
  await show(openingAt())
  await type("paint")
  await press("Enter")
  await type("fix it")
  await press("Enter")
  expect(field().value).toBe("")
  await type("blue")
  await press("Enter")
  expect(rows()).toEqual(["Color Blue"])
  expect(field().value).toBe("fix it")
  await type("fix it now ")
  await press("Enter")
  await press("Backspace")
  expect(field().value).toBe("fix it now ")
  // One step from the root, though it was gone into twice.
  await press("Escape")
  expect(field().placeholder).toBe("Search or do anything")
  expect(field().value).toBe("fix it now ")
  lampRows.pop()
})

test("words typed while others are sent stay, and Enter on them says what they wait for", async () => {
  let land!: () => void
  sent.mockImplementationOnce(() => new Promise((done) => (land = done)))
  const path = [{ kind: "inside", id: "open", source: open } as const]
  await show({ ...openingAt(), path })
  await type("run the tests")
  await press("Enter")
  await type("then push")
  await press("Enter")
  expect(sent).toHaveBeenCalledExactlyOnceWith("run the tests")
  expect(status()).toBe("“run the tests” is still on its way")
  await act(async () => land())
  expect(field().value).toBe("then push")
  expect(status()).toBe("Answered: run the tests")
})

test("words refused once others stand in the field are kept, and why is said there", async () => {
  unsent.mockClear()
  let refuse!: (error: Error) => void
  sent.mockImplementationOnce(() => new Promise((_, no) => (refuse = no)))
  const path = [{ kind: "inside", id: "open", source: open } as const]
  await show({ ...openingAt(), path })
  await type("run the tests")
  await press("Enter")
  await type("then push")
  await act(async () => refuse(new Error("no")))
  expect(unsent).toHaveBeenCalledOnce()
  expect(field().value).toBe("then push")
})

test("a key held down takes no step in or out", async () => {
  await show(openingAt())
  await type("lamp")
  const end = field().value.length
  field().setSelectionRange(end, end)
  await press("ArrowRight", field(), { repeat: true })
  expect(field().value).toBe("lamp")
  await press("ArrowRight")
  expect(rows()).toEqual(["Warm", "Cold"])
  await press("Backspace", field(), { repeat: true })
  expect(rows()).toEqual(["Warm", "Cold"])
  await press("Backspace")
  expect(rows()).not.toEqual(["Warm", "Cold"])
})

test("a key taken late ends its own wait and no other", async () => {
  let land!: () => void
  const waits = (name: string, take: () => Promise<string>): MenuRow => ({
    id: `lamps.${name}`,
    title: name,
    takes: { asks: `Press a key for ${name}`, take },
  })
  const second = vi.fn(async () => "Second")
  const slowly = () =>
    new Promise<string>((done) => (land = () => done("First")))
  const added = [waits("Onekey", slowly), waits("Twokey", second)]
  lampRows.push(...added)
  await show(openingAt())
  await type("onekey")
  await press("Enter")
  await press("F7")
  await press("Escape")
  await type("twokey")
  await press("Enter")
  expect(field().placeholder).toBe("Press a key for Twokey")
  await press("F8")
  expect(second).not.toHaveBeenCalled()
  expect(status()).toBe("“Onekey” is still on its way")
  await act(async () => land())
  expect(field().placeholder).toBe("Press a key for Twokey")
  await press("F8")
  expect(second).toHaveBeenCalledOnce()
  lampRows.splice(-added.length)
})

test("a press on what stands over the rows leaves the keys to the field", async () => {
  await show({ ...openingAt(), path: asks })
  const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true })
  const title = [...document.querySelectorAll("p, h3, div")].findLast(
    ({ textContent }) => textContent === "Merge it?"
  )!
  title.dispatchEvent(press)
  expect(press.defaultPrevented).toBe(true)
})

test("the second click of a double click on the foot does nothing", async () => {
  await show(openingAt())
  await type("lam")
  const foot = () =>
    [...document.querySelectorAll("button")].find((one) =>
      one.textContent?.startsWith("Open")
    )!
  const click = (detail: number) =>
    act(async () => {
      foot().dispatchEvent(new MouseEvent("click", { detail, bubbles: true }))
    })
  await click(2)
  expect(rows()).toEqual(["LampWarm now"])
  await click(1)
  expect(rows()).toEqual(["Warm", "Cold"])
})

test("the second click of a double click answers nothing", async () => {
  await show({ ...openingAt(), path: asks })
  const click = (detail: number) =>
    act(async () => {
      document
        .querySelector("[role=option]")!
        .dispatchEvent(new MouseEvent("click", { detail, bubbles: true }))
    })
  await click(2)
  expect(sent).not.toHaveBeenCalled()
  await click(1)
  expect(sent).toHaveBeenCalledExactlyOnceWith("Yes")
})

test("Enter that takes what an input method offers sends nothing", async () => {
  await show({ ...openingAt(), path: asks })
  await press("1")
  await press("Enter", field(), { isComposing: true })
  expect(sent).not.toHaveBeenCalled()
})

test("an answer refused once the menu is shut is told in a toast", async () => {
  told.mockClear()
  let refuse!: (error: Error) => void
  sent.mockImplementation(() => new Promise((_, no) => (refuse = no)))
  unsent.mockClear()
  await show({ ...openingAt(), path: asks })
  await press("1")
  await press("Enter")
  await act(async () => refuse(new Error("no")))
  // Refused there, the field has the words still.
  expect(unsent).not.toHaveBeenCalled()
  await press("Enter")
  await show(null)
  await vi.waitFor(() =>
    expect(document.querySelector("[role=combobox]")).toBeNull()
  )
  await act(async () => refuse(new Error("no")))
  expect(told).toHaveBeenCalledOnce()
  expect(unsent).toHaveBeenCalledOnce()
})

const within = [{ kind: "inside", id: "lights", source: lights } as const]

test("a row turned in place stays where it is, though it counts as chosen", async () => {
  await show({ ...openingAt(), path: within })
  await type("i")
  const before = rows()
  await press("ArrowDown")
  await press("Enter")
  expect(rows()).toEqual(before)
})

test("looked into, the one in force is chosen till another is picked or words are typed; one set in place leaves the menu there", async () => {
  await show({ ...openingAt(), path: within })
  expect(chosen()).toBe("Dim")
  // Set elsewhere meanwhile, it follows.
  await act(async () => lit.set("Bright"))
  expect(chosen()).toBe("Bright")
  await press("ArrowDown")
  await press("Enter")
  expect(status()).toBe("Dim now")
  expect(chosen()).toBe("Dim")
  expect(shut).not.toHaveBeenCalled()
  // Words choose the nearest, whichever is in force.
  await type("br")
  expect(chosen()).toBe("Bright")
})

test("rows that change under a pointer at rest choose nothing", async () => {
  await show({ ...openingAt(), path: within })
  const over = (movementY: number) =>
    act(async () => {
      document
        .querySelector("[role=option]")!
        .dispatchEvent(
          new MouseEvent("mousemove", { bubbles: true, movementY })
        )
    })
  await over(0)
  expect(chosen()).toBe("Dim")
  await over(4)
  expect(chosen()).toBe("Bright")
})

test("a switch says how it stands and what Enter does, and is turned in place, by a click on it too", async () => {
  await show({ ...openingAt(), path: within })
  await press("ArrowUp")
  await press("ArrowUp")
  expect(chosen()).toBe("All nightOff")
  expect(document.body.textContent).toContain("Turn on")
  await press("Enter")
  expect(lit.turned).toHaveBeenLastCalledWith(true)
  expect(chosen()).toBe("All nightOn")
  expect(status()).toBe("On all night")
  expect(document.body.textContent).toContain("Turn off")
  const row = document.querySelector<HTMLElement>("[aria-selected=true]")!
  await act(async () => row.click())
  expect(lit.turned).toHaveBeenLastCalledWith(false)
  expect(shut).not.toHaveBeenCalled()
})
