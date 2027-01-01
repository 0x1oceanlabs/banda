/**
 * One rule for an Arc's screen (#5698): two sizes, one grey line, one
 * clock. An Arc with every kind of line its talk and its desk show has
 * 14 and 12 alone, code aside; every shut grey line stands at one left
 * edge at one height; and no line says AM or PM. A Task's talk holds the
 * same sizes, line and gaps (#5716). Its pictures are
 * `next-arc-rule-*.png` and `next-task-rule-*.png`.
 */
import { mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  addWork,
  agentCalls,
  call,
  leaveSidebar,
  lineOf,
  passOf,
  pictures,
  send,
  sidebarOf,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** An App with one call, `now`, which answers a price: its folder. */
function pricesApp(inside: string): string {
  const app = join(inside, "prices")
  mkdirSync(app)
  writeFileSync(
    join(app, "app.toml"),
    [
      'id = "prices"',
      'name = "Prices"',
      'about = "Reads a price."',
      'version = "0.1.0"',
      "api = 1",
      'entry = "worker.mjs"',
      "",
    ].join("\n")
  )
  writeFileSync(
    join(app, "methods.json"),
    JSON.stringify({ now: { kind: "call", about: "The price now." } })
  )
  writeFileSync(
    join(app, "worker.mjs"),
    "export const methods = { now: () => ({ answer: { price: 19 } }) }\n"
  )
  return app
}

/** A reply with all a reply may hold: headings, a list, a table, code. */
const REPLY = [
  "intro",
  "",
  "# The offers",
  "",
  "## Helsinki",
  "",
  "### What it costs",
  "",
  "- 16 a month for the server",
  "- 4 a month for `backups`",
  "",
  "| Where | A month |",
  "|---|---|",
  "| Helsinki | 16 |",
  "| Falkenstein | 19 |",
  "",
  "```sh",
  "ssh helsinki uptime",
  "```",
  "",
].join("\n")

/** What is drawn in the card's talk, its message box and its desk: each
 * font size its words have, code aside, with a sample of whose; the left
 * edge and the height of each shut grey line; and all the words. */
const drawn = () => {
  const sizes = new Map<string, string>()
  const parts = document.querySelectorAll(
    "[data-next-card] [data-chat], [data-desk]"
  )
  for (const part of parts) {
    const walk = document.createTreeWalker(part, NodeFilter.SHOW_TEXT)
    for (let node = walk.nextNode(); node; node = walk.nextNode()) {
      const words = node.textContent?.trim()
      const its = node.parentElement
      // A letter drawn in a sign is no type.
      if (!words || !its?.checkVisibility() || its instanceof SVGElement)
        continue
      const style = getComputedStyle(its)
      if (/mono/i.test(style.fontFamily)) continue
      if (!sizes.has(style.fontSize)) sizes.set(style.fontSize, words)
    }
  }
  const quiet = [...document.querySelectorAll("[data-quiet]")]
    .filter(
      (line) =>
        line.checkVisibility() && !line.querySelector("[aria-expanded=true]")
    )
    .map((line) => {
      const box = line.querySelector("[data-quiet-words]")!
      const { left, height } = box.getBoundingClientRect()
      return { left, height, words: box.textContent }
    })
  return {
    sizes: Object.fromEntries(sizes),
    quiet,
    words: [...parts].map((part) => (part as HTMLElement).innerText).join("\n"),
  }
}

/** Holds the rule on what the page draws now. */
async function holds(window: Window) {
  const { sizes, quiet, words } = await window.page.evaluate(drawn)
  expect(Object.keys(sizes).sort(), JSON.stringify(sizes)).toEqual([
    "12px",
    "14px",
  ])
  expect(quiet.length).toBeGreaterThan(0)
  expect(
    new Set(quiet.map((line) => line.left)).size,
    JSON.stringify(quiet)
  ).toBe(1)
  expect(
    new Set(quiet.map((line) => line.height)).size,
    JSON.stringify(quiet)
  ).toBe(1)
  expect(words).not.toMatch(/\b[AP]M\b/)
  return quiet.map((line) => line.words)
}

test("an Arc's screen has two sizes, one grey line at one edge and one clock (#5698)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const work = join(window.dir, "root", "Work")
  window.banda("app", "install", pricesApp(work))
  writeFileSync(join(work, "day.md"), REPLY)
  await send(window, "banda arc")
  const arc = { dir: await passOf(window) }
  const id = threadNamed(window, "banda arc")!.id
  await send(window, "compare providers")
  const other = threadNamed(window, "compare providers")!.id
  call(window, "agents.make_arc", { task: id, arc: true })
  const does = async (tool: string, ask: object) => {
    const said = await agentCalls(arc, tool, ask)
    expect(said.isError, said.content[0].text).toBeFalsy()
  }
  // A goal is a page of its Memory, in its Project's folder of the data.
  const projects = join(window.dir, "data", "projects")
  for (const project of readdirSync(projects)) {
    const goals = join(projects, project, "memory", "arcs", id, "goals")
    mkdirSync(goals, { recursive: true })
    writeFileSync(join(goals, "servers.md"), "# Servers under 50 a month\n")
  }
  const sidebar = sidebarOf(page)
  await sidebar.locator("[data-arc]").click()
  await leaveSidebar(page)
  const card = page.locator("[data-next-card]")
  const field = card.getByRole("textbox", { name: "Message to Fake AI" })
  const say = async (words: string) => {
    await field.fill(words)
    await field.press("Enter")
  }
  const done = () =>
    expect
      .poll(() => threadNamed(window!, "banda arc")?.latest?.state, {
        timeout: 40_000,
      })
      .toBe("done")

  // A reply with headings, a list, a table and code.
  await say("cat day.md")
  await expect(card.getByRole("table")).toBeVisible()
  // A table is words: its cells are 14, as the reply is.
  await expect(card.getByRole("cell").first()).toHaveCSS("font-size", "14px")
  await done()

  // Its desk: what it watches, its Plan, and a Task it leads that asks.
  await does("wait", {
    every: "1h",
    call: "prices.now",
    to: "Price of the server in Helsinki",
  })
  await does("wait", { every: "1d", at: "04:00", to: "Tidy the notes" })
  await does("plan", {
    steps: [
      { text: "Read the offers", state: "done" },
      { text: "Pick a provider", state: "in_progress" },
      { text: "Move the server", state: "pending" },
    ],
  })

  // It looks in twice with nothing to say: one line.
  await does("wait", { after: "0.1m", to: "say nothing" })
  await does("wait", { after: "0.2m", to: "look first and say nothing" })
  await expect(card.getByText(/^Looked in 2 times/)).toBeVisible({
    timeout: 60_000,
  })

  // It asks and tells another Task, and that one writes back.
  // A turn that runs: a thought, what it sent and a call are the same
  // grey line, with no sign, at the talk's edge.
  await say("doing think weighing the offers")
  await expect(card.getByText(/^(Thinking|Thought)/)).toBeVisible()
  await does("send", { task: other, text: "what is the price now" })
  await does("tell", { task: other, text: "The price is 16 now." })
  await expect(
    card.getByText(
      /^Asked compare providers · (\S+ )?\d\d:\d\d · (delivered|answered)$/
    )
  ).toBeVisible()
  await expect(
    card.getByText(/^Told compare providers · (\S+ )?\d\d:\d\d · delivered$/)
  ).toBeVisible()
  call(window, "agents.send", {
    thread: id,
    // A command longer than a line: its grey line is cut to one, which
    // `holds` sees by every shut line's one height.
    text: `doing execute ls ${"a-long-folder/".repeat(30)}`,
    steer: true,
  })
  await expect(card.getByText(/^Running ls/)).toBeVisible()
  const running = await holds(window)
  // The thought is in the turn's own line, with its call (#5716).
  for (const words of [/^Asked /, /^Told /, /^Running ls/])
    expect(
      running.some((line) => words.test(line ?? "")),
      String(words)
    ).toBe(true)
  await expect(
    card.locator("[data-chat=talk] [data-slot=trace-icon]:visible")
  ).toHaveCount(0)
  call(window, "agents.send", { thread: id, text: "go", steer: true })
  await done()
  call(window, "agents.send", {
    thread: other,
    text: `banda call agents.tell ${JSON.stringify({ task: id, text: "Helsinki is the cheapest, twenty a month." })}`,
  })
  await expect(card.getByText(/compare providers wrote/)).toBeVisible({
    timeout: 40_000,
  })
  await done()
  await does("send", { harness: "fake", text: "ask" })
  await expect(
    sidebar
      .getByRole("option", { name: /^ask/ })
      .getByRole("img", { name: "Asks you" })
  ).toBeVisible()
  await page.waitForTimeout(3000)
  await done()

  // It asks its Person, and works: a thought, a call, sub-agents.
  call(window, "agents.ask", {
    task: id,
    title: "Do we move to the new server?",
    about: "Helsinki is cheaper by three a month.",
    choices: [
      { name: "Move", note: "An hour of work.", pick: true },
      { name: "Stay" },
    ],
  })
  await say("sub-agents")
  await page.getByRole("tab", { name: "Details" }).click()
  await expect(card.getByText("The sub-agents said: alpha.")).toBeVisible()
  await holds(window)
  await done()

  // Its limit stops it, and it waits for the reset.
  await say("limit")
  const until = card.getByRole("button", { name: /^Wait until / })
  await expect(until).toBeVisible({ timeout: 30_000 })
  await until.click()
  // Put off, it leaves the front, as any Task does: the Pane beside it, of
  // its Tasks, is there then.
  await expect(card.locator("[data-chat=talk]")).toHaveCount(0)
  await sidebar.locator("[data-arc]").click()
  await leaveSidebar(page)
  await expect(card.getByText(/^Paused until /)).toBeVisible()

  // A short turn's "Worked for" shows only under the pointer and takes
  // no room: the next turn stands 24 px under its words, as any does.
  const gaps = await page.evaluate(() => {
    const rows = [
      ...document.querySelector("[data-chat=talk]")!.children,
    ] as HTMLElement[]
    // A row off the screen is a placeholder until it is laid out.
    for (const row of rows) row.style.contentVisibility = "visible"
    const top = (row: Element) => row.getBoundingClientRect().top
    return rows.flatMap((row, at) => {
      const words = rows[at - 1]?.querySelectorAll("[data-quotable]")
      const next = rows[at + 1]
      if (getComputedStyle(row).opacity !== "0" || !words?.length || !next)
        return []
      const bottom = [...words].at(-1)!.getBoundingClientRect().bottom
      return [Math.round(top(next) - bottom)]
    })
  })
  expect(gaps.length).toBeGreaterThan(0)
  expect(new Set(gaps), JSON.stringify(gaps)).toEqual(new Set([24]))

  const lines = await holds(window)
  for (const words of [
    /^Now an Arc · (\S+ )?\d\d:\d\d · with a Memory of its own$/,
    /^Looked in 2 times · (\S+ )?\d\d:\d\d.* · nothing for you$/,
    /^Came by itself · (\S+ )?\d\d:\d\d · compare providers answered$/,
    /^Came by itself · (\S+ )?\d\d:\d\d · compare providers wrote$/,
    /^Came by itself · (\S+ )?\d\d:\d\d · A Task of yours asks you · .+$/,
    /^Worked for /,
    /^Paused until (\S+ )?\d\d:\d\d · goes on by itself$/,
  ])
    expect(
      lines.some((line) => words.test(line ?? "")),
      String(words)
    ).toBe(true)
  await pictures(window, "next-arc-rule", [1440, 728, 390])
})

test("a Task's talk has the same two sizes, the one grey line with no sign, and the same gaps (#5716)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  writeFileSync(join(window.dir, "root", "Work", "day.md"), REPLY)
  await send(window, "cat day.md")
  const id = threadNamed(window, "cat day.md")!.id
  await lineOf(page, "cat day.md").click()
  await leaveSidebar(page)
  const card = page.locator("[data-next-card]")
  const field = card.getByRole("textbox", { name: "Message to Fake AI" })
  const say = async (words: string) => {
    await field.fill(words)
    await field.press("Enter")
  }
  const done = () =>
    expect
      .poll(() => threadNamed(window!, "cat day.md")?.latest?.state, {
        timeout: 40_000,
      })
      .toBe("done")
  await expect(card.getByRole("table")).toBeVisible()
  await expect(card.getByRole("cell").first()).toHaveCSS("font-size", "14px")

  // A turn that changed a file folds into one grey line after its words,
  // which says what it did.
  await say("edit")
  await done()
  await expect(card.getByText(/^Worked for .* · edited a file$/)).toBeVisible()

  // A turn that runs: a thought and a call are that same line, no sign.
  await say("doing think weighing the offers")
  await expect(card.getByText(/^(Thinking|Thought)/)).toBeVisible()
  call(window, "agents.send", {
    thread: id,
    text: "doing execute ls",
    steer: true,
  })
  await expect(card.getByText(/^Running ls/)).toBeVisible()
  const running = await holds(window)
  // The thought is in the turn's own line, with its call.
  expect(running.some((line) => /^Running ls/.test(line ?? ""))).toBe(true)
  await expect(
    card.locator("[data-chat=talk] [data-slot=trace-icon]:visible")
  ).toHaveCount(0)
  call(window, "agents.send", { thread: id, text: "go", steer: true })
  await done()
  await say("edit")
  await done()

  // A fold stands 8 px under its turn's words, and the next turn 24 px
  // under the fold, as in an Arc's talk.
  const gaps = await page.evaluate(() => {
    const rows = [
      ...document.querySelector("[data-next-card] [data-chat=talk]")!.children,
    ] as HTMLElement[]
    for (const row of rows) row.style.contentVisibility = "visible"
    const box = (one: Element) => one.getBoundingClientRect()
    return rows.flatMap((row, at) => {
      const fold = row.querySelector(":scope > [data-quiet] [data-quiet-words]")
      const words = rows[at - 1]?.querySelectorAll("[data-quotable]")
      const next = rows[at + 1]
      if (!fold?.textContent?.startsWith("Worked for") || !words?.length)
        return []
      const over = box(fold).top - box([...words].at(-1)!).bottom
      return [
        [
          Math.round(over),
          next ? Math.round(box(next).top - box(fold).bottom) : 24,
        ],
      ]
    })
  })
  // A turn that changed files has their card between the two.
  expect(gaps.length).toBeGreaterThan(0)
  expect(new Set(gaps.map(String)), JSON.stringify(gaps)).toEqual(
    new Set(["8,24"])
  )

  // It asks: its card's words are the talk's two sizes too.
  call(window, "agents.ask", {
    task: id,
    title: "Do we move to the new server?",
    about: "Helsinki is cheaper by three a month.",
    choices: [
      { name: "Move", note: "An hour of work.", pick: true },
      { name: "Stay" },
    ],
  })
  const question = card.locator("[data-ask]")
  await expect(question.getByRole("radio", { name: /^Move/ })).toBeVisible()
  await expect(question.getByText("Fake AI asks")).toHaveCSS(
    "font-size",
    "12px"
  )
  const lines = await holds(window)
  expect(lines.some((line) => /^Worked for /.test(line ?? ""))).toBe(true)
  await pictures(window, "next-task-rule", [1440, 390])
})
