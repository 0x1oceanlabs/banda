import type { SeenTab } from "@banda/contract/browser"
import { expect, test } from "vitest"
import {
  askNote,
  askWords,
  cardOf,
  cardsOf,
  moreWords,
  type Task,
  taskTabs,
  waits,
} from "./tab-cards"

const tab = (id: number, more: Partial<SeenTab> = {}): SeenTab => ({
  id,
  url: "https://github.com/0x1oceanlabs/banda/pulls",
  title: "Pull requests",
  driven: false,
  lent: false,
  place: "machine",
  ...more,
})

/** The Task whose cards are drawn: its turn runs. */
const TASK: Task = { thread: "t1", agent: "a1", running: true }
/** A tab `agent` is in now, at `step`. */
const drives = (step = "Reading the page", agent = "a1") => ({
  driving: { agent, step },
  here: true,
})

test("a Task's tabs are those its Agent's call came to last, was stopped in or handed over; never the Person's own, nor another Task's", () => {
  const tabs = [
    tab(1, drives()),
    // The Person opened it themselves: no Agent's call came to it.
    tab(2),
    // Another Task drives it now.
    tab(3, drives("Clicking", "a2")),
    // Stopped there, and handed over: the Task's still.
    tab(4, { ...drives("Clicking", "a2"), stopped: "a1" }),
    tab(5, { handed: { agent: "a1", why: "Sign in to GitHub" } }),
    tab(6, { stopped: "a2" }),
  ]
  expect(taskTabs(tabs, "a1").map((each) => each.id)).toEqual([1, 4, 5])
  expect(taskTabs(tabs, "a2").map((each) => each.id)).toEqual([3, 4, 6])
  expect(taskTabs(tabs, "a3")).toEqual([])
})

test("the Agent drives: the step in words, Stop and Watch; with no turn running, or a title still to come, Watch alone", () => {
  expect(cardOf(tab(1, drives()), TASK)).toMatchObject({
    standing: "drives",
    title: "Pull requests",
    site: "github.com",
    words: "Reading the page",
    acts: ["stop", "watch"],
  })
  // Its machine goes on naming the Agent after its turn ended.
  const idle = cardOf(tab(1, drives()), { ...TASK, running: false })
  expect(idle).toMatchObject({ standing: "idle", acts: ["watch"] })
  expect(idle.words).toBeUndefined()
  expect(waits(idle)).toBe(false)
  // A page with no title yet goes by its address, without its scheme.
  expect(
    cardOf(
      tab(1, { ...drives(), title: "", url: "http://localhost:5173/" }),
      TASK
    )
  ).toMatchObject({ title: "localhost:5173/", site: "localhost:5173" })
  expect(cardOf(tab(1, { ...drives(), title: "", url: "" }), TASK).title).toBe(
    "New Tab"
  )
})

test("of the tabs its Agent called on, the one it is in now drives, and comes first; the others are its plain cards (#4257)", () => {
  const left = tab(1, { ...drives("Clicking"), here: false })
  expect(cardOf(left, TASK)).toMatchObject({
    standing: "idle",
    acts: ["watch"],
  })
  const { shown } = cardsOf([tab(2, drives()), left], TASK)
  expect(shown.map((card) => [card.tab.id, card.standing])).toEqual([
    [2, "drives"],
    [1, "idle"],
  ])
})

test("a tab handed to the Person says whose turn it is, with the Agent's reason as its title, and hands back", () => {
  const card = cardOf(
    tab(1, {
      ...drives(),
      url: "https://github.com/login",
      handed: { agent: "a1", why: "Sign in to GitHub" },
    }),
    TASK
  )
  expect(card).toMatchObject({
    standing: "handed",
    title: "Sign in to GitHub",
    site: "github.com",
    words: "Your turn",
    acts: ["watch", "hand-back"],
  })
  expect(waits(card)).toBe(true)
})

test("a tab the Person stopped the Agent in says so, and lets it drive again", () => {
  const card = cardOf(tab(1, { ...drives(), stopped: "a1" }), TASK)
  expect(card).toMatchObject({
    standing: "stopped",
    words: "Stopped",
    acts: ["let-drive", "watch"],
  })
  expect(waits(card)).toBe(true)
  // Another Agent stopped there is not this Task's wait.
  expect(cardOf(tab(1, { ...drives(), stopped: "a2" }), TASK).standing).toBe(
    "drives"
  )
})

test("a site the Task asks for is its tab's card: the Question in words, and Deny, Always, Once", () => {
  const asking = tab(1, {
    ...drives("Opening github.com"),
    asks: "github.com",
    question: { thread: "t1", ask: "q1" },
  })
  const card = cardOf(asking, TASK)
  expect(card).toMatchObject({
    standing: "asks",
    site: "github.com",
    words: "Asks you",
    acts: ["deny", "always", "once"],
  })
  expect(waits(card)).toBe(true)
  expect(askWords(card.site, "arc")).toBe(
    "Let this Task use github.com on arc?"
  )
  expect(askNote("arc")).toBe(
    "Once is for this Task, until Banda restarts. Always and Deny are for every Agent on arc."
  )
  // A Question of another Task's is not answered from this one.
  expect(cardOf(asking, { ...TASK, thread: "t2" }).standing).toBe("drives")
  // A machine that names no Question has none to answer here.
  expect(
    cardOf(tab(1, { ...drives(), asks: "github.com" }), TASK).standing
  ).toBe("drives")
  // Handed over meanwhile, the tab is the Person's first.
  expect(
    cardOf({ ...asking, handed: { agent: "a1", why: "Sign in" } }, TASK)
      .standing
  ).toBe("handed")
})

test("two cards show, the tab opened last first, and the rest fold into one line", () => {
  const ids = (cards: readonly { tab: SeenTab }[]) =>
    cards.map((card) => card.tab.id)
  const one = cardsOf([tab(1, drives())], TASK)
  expect([ids(one.shown), ids(one.more)]).toEqual([[1], []])
  const two = cardsOf([tab(1, drives()), tab(2, drives())], TASK)
  expect([ids(two.shown), ids(two.more)]).toEqual([[2, 1], []])
  const four = cardsOf(
    [1, 2, 3, 4].map((id) => tab(id, drives())),
    TASK
  )
  expect([ids(four.shown), ids(four.more)]).toEqual([
    [4, 3],
    [2, 1],
  ])
  expect(moreWords(2, "arc")).toBe("2 more tabs on arc")
  expect(moreWords(1, "arc")).toBe("1 more tab on arc")
  // Only the Task's own are counted.
  expect(cardsOf([tab(1), tab(2, drives("x", "a2"))], TASK)).toEqual({
    shown: [],
    more: [],
  })
})

test("a tab that waits for the Person is always among the cards shown, first", () => {
  const ids = (cards: readonly { tab: SeenTab }[]) =>
    cards.map((card) => card.tab.id)
  const handed = { handed: { agent: "a1", why: "Sign in" } }
  const some = cardsOf(
    [tab(1, handed), tab(2, drives()), tab(3, drives()), tab(4, drives())],
    TASK
  )
  expect([ids(some.shown), ids(some.more)]).toEqual([
    [1, 4],
    [3, 2],
  ])
  // More wait than two cards hold: each still shows.
  const all = cardsOf(
    [
      tab(1, drives()),
      tab(2, handed),
      tab(3, { stopped: "a1" }),
      tab(4, {
        ...drives(),
        asks: "a.test",
        question: { thread: "t1", ask: "q" },
      }),
    ],
    TASK
  )
  expect([ids(all.shown), ids(all.more)]).toEqual([[2, 3, 4], [1]])
})

test("a Question asked on two tabs is one card, the first tab's; the other is a plain card (#2779)", () => {
  const asked = {
    ...drives(),
    asks: "github.com",
    question: { thread: "t1", ask: "q" },
  }
  const { shown, more } = cardsOf([tab(1, asked), tab(2, asked)], TASK)
  expect(
    [...shown, ...more].map((card) => [card.tab.id, card.standing])
  ).toEqual([
    [1, "asks"],
    [2, "drives"],
  ])
})

test("a Question one tab cannot draw, as one handed to the Person, is drawn by the next tab it was asked on", () => {
  const asked = {
    ...drives(),
    asks: "github.com",
    question: { thread: "t1", ask: "q" },
  }
  const handed = { ...asked, handed: { agent: "a1", why: "Sign in" } }
  const { shown, more } = cardsOf([tab(1, handed), tab(2, asked)], TASK)
  expect([...shown, ...more].map((card) => card.standing)).toEqual([
    "handed",
    "asks",
  ])
})
