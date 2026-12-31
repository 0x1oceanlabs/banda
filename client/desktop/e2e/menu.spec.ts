import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  addWork,
  agentRuns,
  bandaMenu,
  call,
  draftTask,
  openNew,
  placeOf,
  read,
  startWindow,
  tasksOf,
  type Window,
  terminalTile,
  ownTile,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("what closes over a Pane leaves its keys: typed on a Thread with the Drawer lifted, and in a terminal after the Banda menu", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  // The lifted Drawer keeps a Thread of its own: this is the one in front.
  const thread = page.locator("[data-tile][data-focused=true]")
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })

  // The Drawer's Thread is under no layer. Lifted, the Drawer stays
  // mounted, and words typed on the Thread still reach its message box.
  const drawer = page.getByRole("dialog", { name: "Drawer" })
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await drawer.locator("[data-tile]").focus()
  await page.keyboard.type("dr")
  await expect(
    drawer.getByRole("textbox", { name: "Message to Fake AI" })
  ).toHaveText("dr")
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).not.toHaveAttribute("data-drawer")
  await thread.focus()
  await expect(composer).not.toBeFocused()
  await page.keyboard.type("zq")
  await expect(composer).toHaveText("zq")

  // A terminal reads keys only in its own field, whichever way the menu
  // was opened.
  await openNew(page, "Terminal")
  const screen = terminalTile(page).getByRole("region", {
    name: "Terminal screen",
  })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  const search = page
    .getByRole("dialog", { name: "Banda menu" })
    .getByRole("combobox", { name: "Search" })
  // Its field takes the keys, and Esc gives them back.
  const typedAfter = async (open: () => Promise<void>, file: string) => {
    await open()
    await expect(search).toBeFocused()
    await page.keyboard.press("Escape")
    await expect
      .poll(() =>
        page.evaluate(() => !!document.activeElement?.closest("[data-tile]"))
      )
      .toBe(true)
    await page.keyboard.type(`echo back > ${file}`)
    await page.keyboard.press("Enter")
    await expect
      .poll(() => read(join(dir, "root", "Work", file)))
      .toBe("back\n")
  }
  // Alt+Space opens it, the sidebar shown.
  await typedAfter(() => page.keyboard.press("Alt+Space"), "by-key.txt")
})

test("Alt+Space opens the Banda menu: it finds a Thread, and Alt+Enter starts one with the words", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  const hello = await ownTile(page, thread)

  // Its key opens it, and Esc closes it.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await sidebar.screenshot({ path: "test-results/26-sidebar.png" })
  await page.keyboard.press("Alt+Space")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  // Seen and at rest, the Task calls no one: with nothing else to say, it
  // is among the last ones open.
  await expect(menu.getByRole("group", { name: "Recent Tasks" })).toContainText(
    "hello"
  )
  await expect(menu.getByRole("group", { name: "Suggested" })).toContainText(
    "New Task"
  )
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // Alt+Space, the sidebar shown; the words find the Thread, and New
  // Thread with them waits last.
  await bandaMenu(page)
  const search = menu.getByRole("combobox", { name: "Search" })
  await search.fill("hel")
  await expect(menu.getByRole("option").first()).toContainText("hello")
  await expect(
    menu.getByRole("option", { name: /New Task\s*“hel”/ })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/26-banda-menu.png" })

  // Esc clears the words first, and the menu stays.
  await page.keyboard.press("Escape")
  await expect(search).toHaveValue("")
  await expect(menu).toBeVisible()

  // Alt+Enter starts a Thread with the words.
  await search.fill("write a poem")
  await page.keyboard.press("Alt+Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByText("You said: write a poem")).toBeVisible()

  // A row that opens a Pane leaves the focus where that Pane puts it, in
  // its message box, once the menu has gone too: the menu gives the focus
  // back only where none is (#946).
  await bandaMenu(page)
  await search.fill("hello")
  await expect(menu.getByRole("option").first()).toContainText("hello")
  await page.keyboard.press("Enter")
  await expect(page.locator("[data-slot=dialog-content]")).toHaveCount(0)
  await expect(hello.composer).toBeFocused()

  // Alt+K opens it at its Actions, each with its key; Alt+K again closes it.
  await page.keyboard.press("Alt+K")
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "Show or hide the sidebar"
  )
  // Its long rows cut inside the card, which never scrolls sideways
  // (#4458).
  await expect
    .poll(() =>
      menu
        .locator("[role=option] .truncate")
        .evaluateAll((titles) =>
          titles.some((title) => title.scrollWidth > title.clientWidth)
        )
    )
    .toBe(true)
  expect(
    await menu.evaluate((card) => card.scrollWidth - card.clientWidth)
  ).toBe(0)
  await page.keyboard.press("Alt+K")
  await expect(menu).toBeHidden()
})

test("the Banda menu goes into a Project, and Tab shows what a row can do", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  // Enter goes into a Project: its new Thread, then its Threads; Backspace
  // in the empty field comes back out.
  await bandaMenu(page)
  await search.fill("work")
  await expect(menu.getByRole("option").first()).toContainText("Work")
  await search.press("Enter")
  await expect(menu.getByText("Work", { exact: true })).toBeVisible()
  await expect(menu.getByRole("option").first()).toContainText("New Task here")
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "hello"
  )
  await search.press("Backspace")
  await expect(menu.getByRole("group", { name: "Suggested" })).toBeVisible()

  // Tab on a Thread shows its acts; Archive thread puts it away.
  await search.fill("hello")
  await search.press("Tab")
  const acts = menu.getByRole("listbox", { name: "Actions" })
  await expect(acts).toContainText("Open in a new window")
  // Esc shuts the act list, and the menu stays.
  await search.press("Escape")
  await expect(acts).toBeHidden()
  await expect(menu).toBeVisible()
  await search.press("Tab")
  await expect(acts).toContainText("Open in a new window")
  await page.screenshot({ path: "test-results/27-banda-menu-acts.png" })
  // Later… stands before it (ADR 0074): it is picked by its name.
  await expect(acts).toContainText("Later…")
  await acts.getByRole("option", { name: /Archive thread/ }).click()
  await expect(menu).toBeHidden()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(placeOf(sidebar, "Archive")).toHaveCount(1)
  await expect(thread).toBeHidden()
})

test("banda menu opens the Banda menu at a route, from outside the window", async () => {
  window = await startWindow()
  const { page, banda } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  // At its Actions: the key sheet.
  banda("menu", "actions")
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "Show or hide the sidebar"
  )
  // In a Project, by its name, though the menu is open.
  banda("menu", "project.work")
  await expect(menu.getByText("Work", { exact: true })).toBeVisible()
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "hello"
  )
  // Other words are typed in.
  banda("menu", "hello")
  await expect(search).toHaveValue("hello")
  await expect(menu.getByRole("option").first()).toContainText("hello")
  await page.screenshot({ path: "test-results/29-banda-menu-route.png" })

  // A settings route opens the settings Pane there, under the menu.
  await page.keyboard.press("Escape")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  banda("menu", "settings.appearance")
  await expect(
    page
      .getByRole("region", { name: "Settings", exact: true })
      .getByRole("heading", { name: "Appearance" })
  ).toBeVisible()
})

test("with no Pane in focus, the window's keys work as the Banda menu fades", async () => {
  window = await startWindow()
  const { page } = window
  // Nothing open: no Pane's tile takes the focus as the menu closes.
  await addWork(window)
  await expect(page.getByText("Nothing open")).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()

  // The menu's fade, a tenth of a second, held until let go: Base UI keeps
  // a closing dialog until its animation ends.
  const hold = await page.addStyleTag({
    content:
      "[data-slot=dialog-content][data-closed] { animation-duration: 600s !important }",
  })
  const holding = (on: boolean) =>
    hold.evaluate((style, on) => {
      ;(style as HTMLStyleElement).disabled = !on
    }, on)
  const fading = page.locator("[role=dialog][data-closed]")
  // Alt+Space opens the menu, the sidebar hidden.
  const search = async () => {
    await expect(sidebar).toBeHidden()
    await holding(true)
    await page.keyboard.press("Alt+Space")
    await expect(
      page.getByRole("dialog", { name: "Banda menu" }).getByRole("combobox")
    ).toBeFocused()
  }
  // Esc closes it, and it fades. The focus is in it still, or back in
  // what the window shows with nothing open, which is no Pane's tile: the
  // keys work either way.
  const shut = async () => {
    await page.keyboard.press("Escape")
    await expect(fading).toHaveCount(1)
  }
  const letGo = async () => {
    await holding(false)
    await expect(fading).toHaveCount(0)
  }
  // The page's requestAnimationFrame callbacks held until let go, as a
  // busy runner's come late after the keys. Only those: the page still
  // paints, and its CSS animations run. A frame asked for before the hold
  // runs first: Base UI asks for one frame for all its parts, and would
  // add a later ask to it. Let go, the held callbacks run in one frame and
  // the check after sees what they did: a refocus asked for a frame later
  // still, which Base UI does not do, would pass it.
  const holdFrames = () =>
    page.evaluateHandle(async () => {
      const request = requestAnimationFrame.bind(globalThis)
      const cancel = cancelAnimationFrame.bind(globalThis)
      const held = new Map<number, FrameRequestCallback>()
      let last = 0
      Object.assign(globalThis, {
        requestAnimationFrame: (callback: FrameRequestCallback) => {
          held.set(--last, callback)
          return last
        },
        cancelAnimationFrame: (id: number) => held.delete(id) || cancel(id),
      })
      await new Promise((ran) => request(ran))
      return () =>
        new Promise<void>((ran) => {
          Object.assign(globalThis, {
            requestAnimationFrame: request,
            cancelAnimationFrame: cancel,
          })
          request((now) => {
            for (const callback of held.values()) callback(now)
            ran()
          })
        })
    })

  // Alt+A shows the sidebar while the menu fades (#1065).
  await search()
  await shut()
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await expect(fading).toHaveCount(1)
  await letGo()
  await page.keyboard.press("Alt+A")

  // Alt+O opens the overview the same way, and the overview keeps the
  // focus, though the next frame's callbacks run only after Alt+O: Base
  // UI would give the fading menu the focus once more a frame after it
  // closed.
  await search()
  const frames = await holdFrames()
  await shut()
  await page.keyboard.press("Alt+KeyO")
  const overview = page.locator("[data-overview] input")
  await expect(overview).toBeFocused()
  await frames.evaluate((letFramesGo) => letFramesGo())
  await expect(overview).toBeFocused()
  await expect(fading).toHaveCount(1)
  await letGo()
})

/** Enter on the Task that asks, once the menu has heard that it does. */
const looksIn = async (menu: Locator) => {
  await expect(menu.getByRole("button", { name: /^Answer/ })).toBeVisible()
  await menu.page().keyboard.press("Enter")
}

test("an Agent's question is answered in the Banda menu, and Enter alone answers nothing", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("choose a colour")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Which colour?" })
  await expect(question).toBeVisible()

  const menu = await bandaMenu(page)
  const field = menu.getByRole("combobox", { name: "Search" })
  const answers = menu.getByRole("option")
  // The Task that asks leads the menu: Enter looks into its question.
  await expect(answers.first()).toContainText("choose a colour")
  await looksIn(menu)
  const asked = menu.getByRole("heading", { name: "Which colour?" })
  await expect(asked).toBeVisible()
  await expect(answers).toHaveCount(2)
  await expect(menu.getByRole("option", { selected: true })).toHaveCount(0)
  await page.keyboard.press("Enter")
  await expect(answers).toHaveCount(2)
  await expect(menu.getByRole("status")).toHaveCount(0)
  // Its number chooses, and sends nothing.
  await page.keyboard.press("2")
  await expect(menu.getByRole("option", { selected: true })).toContainText(
    "Blue"
  )
  await expect(field).toHaveValue("2")
  await expect(asked).toBeVisible()
  await page.keyboard.press("Enter")
  await expect(menu.getByRole("status")).toHaveText("Answered: Blue")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  await expect(thread.getByText("You chose Blue.")).toBeVisible()

  // In the Person's own words too.
  await composer.fill("choose once more")
  await composer.press("Enter")
  await expect(question.last()).toBeVisible()
  await bandaMenu(page)
  await looksIn(menu)
  await expect(answers).toHaveCount(2)
  // A number they start with is not lost, and answers nothing.
  await page.keyboard.type("2")
  await expect(menu.getByRole("option", { selected: true })).toContainText(
    "Blue"
  )
  await page.keyboard.type(" greens")
  await expect(answers).toHaveText(/2 greens/)
  await page.keyboard.press("Enter")
  await expect(menu.getByRole("status")).toHaveText("Answered: 2 greens")
  await page.keyboard.press("Escape")
  await expect(thread.getByText("You chose 2 greens.")).toBeVisible()
})

test("a Question answered elsewhere while the Banda menu shows it says so, and is answered no more", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect.poll(() => tasksOf(window)[0]?.latest?.state).toBe("done")
  const task = tasksOf(window)[0]!.id
  call(window, "agents.ask", {
    task,
    title: "Merge the last sizes?",
    about: "Checks passed. No key got slower.",
    choices: [{ name: "Merge both", pick: true }, { name: "Not yet" }],
  })
  await expect(thread.getByText("Merge the last sizes?").last()).toBeVisible()

  const menu = await bandaMenu(page)
  const answers = menu.getByRole("option")
  await looksIn(menu)
  await expect(menu.getByText("No key got slower.")).toBeVisible()
  await expect(answers).toHaveCount(2)
  await expect(answers.first()).toContainText("Recommended")
  await page.keyboard.press("1")
  const item = tasksOf(window)[0]!.asking![0]!.item
  call(window, "agents.answer", { item, choice: "decline" })
  await expect(menu.getByText("Skipped")).toBeVisible()
  await expect(answers).toHaveText(["Open the Task"])
})

test("words typed in the Banda menu go to the Person's Arc, which it names; with no Arc it offers none", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect.poll(() => tasksOf(window)[0]?.latest?.state).toBe("done")
  const task = tasksOf(window)[0]!.id
  let menu = await bandaMenu(page)
  await page.keyboard.type("how is the release")
  const uses = menu.getByRole("group", { name: "Use these words" })
  await expect(uses.getByRole("option").first()).toContainText("New Task")
  await expect(menu.getByRole("option", { name: /^Ask / })).toHaveCount(0)
  await page.keyboard.press("Escape")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  call(window, "agents.rename", { thread: task, title: "Banda ARC" })
  call(window, "agents.make_arc", { task, arc: true })
  menu = await bandaMenu(page)
  await page.keyboard.type("how is the release")
  const row = uses.getByRole("option", { name: /^Ask Banda ARC/ })
  await expect(row).toBeVisible()
  // New Task stays the first of them, so Enter does what it did.
  await expect(uses.getByRole("option").first()).toContainText("New Task")
  await page.keyboard.press("ArrowDown")
  await expect(row).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByText("Sent to Banda ARC")).toBeVisible()
  await expect(page.getByText("how is the release").first()).toBeVisible()
  expect(tasksOf(window)).toHaveLength(1)
})

test("a Task at work is looked into from the Banda menu: its Plan, Stop, and words written to it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("sort the list and wait")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()
  const steps = [
    { text: "Read the list", state: "done" },
    { text: "Sort it", state: "in_progress" },
  ]
  const kept = await agentRuns(
    window,
    ...["call", "agents.plan", "--params", JSON.stringify({ steps })]
  )
  expect(kept.code, kept.stderr).toBe(0)

  const menu = await bandaMenu(page)
  const options = menu.getByRole("option")
  await expect(options.first()).toContainText("sort the list")
  await page.keyboard.press("ArrowRight")
  await expect(options).toHaveCount(3)
  await expect(options.first()).toHaveText("Open the Task")
  await expect(menu.getByText("Sort it")).toBeVisible()
  await expect(menu.getByText(/^Working/)).toBeVisible()
  await page.keyboard.press("ArrowDown")
  await expect(menu.getByRole("option", { selected: true })).toContainText(
    "Stop"
  )
  await page.keyboard.press("Enter")
  await expect(menu.getByRole("status")).toHaveText("Stopped")
  await expect(options.first()).toContainText("sort the list")
  await page.keyboard.press("ArrowRight")
  await expect(options.first()).toHaveText("Open the Task")
  await page.keyboard.type("2 by name")
  await expect(options).toHaveText(["“2 by name”"])
  await page.keyboard.press("Enter")
  await expect(menu.getByRole("status")).toContainText("Sent to")
  await page.keyboard.press("Escape")
  await expect(thread.getByText("2 by name").first()).toBeVisible()
})

test("a new Task is looked into from the words typed: where it starts is picked, and Enter starts it (ADR 0233)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const menu = await bandaMenu(page)
  const options = menu.getByRole("option")
  const search = menu.getByRole("combobox", { name: "Search" })
  await search.fill("sort the list")
  await expect(options.first()).toContainText("New Task")
  await page.keyboard.press("ArrowRight")
  await expect(options.first()).toContainText("“sort the list”")
  await expect(search).toHaveValue("sort the list")
  const project = options.filter({
    has: page.getByText("Project", { exact: true }),
  })
  await project.click()
  await expect(search).toHaveValue("")
  await options.filter({ hasText: "No Project" }).click()
  await expect(project).toContainText("No Project")
  await project.click()
  await options.filter({ hasText: "Work" }).click()
  await expect(project).toContainText("Work")
  await expect(search).toHaveValue("sort the list")
  await page.keyboard.press("Enter")
  await expect(menu).toBeHidden()
  await expect
    .poll(() => JSON.stringify(tasksOf(window)))
    .toContain("sort the list")
})
