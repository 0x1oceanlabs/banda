import { writeFileSync } from "node:fs"
import { expect, test } from "@playwright/test"
import {
  threadNamed,
  call,
  clickNotice,
  countNotes,
  desktopOf,
  draftTask,
  projectId,
  sendAndLeave,
  setInFront,
  setQuiet,
  startWindow,
  type Window,
  send,
  sidebarOf,
  toastsOf,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Thread that finishes while the Person is elsewhere calls them with a sound", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const notes = await countNotes(page)

  // A turn the Person watches end makes no sound.
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect(thread.getByText("Fake AI is working…")).toBeHidden()
  await page.waitForTimeout(500)
  expect(await notes()).toBe(0)

  // One that ends while they are in another Thread does.
  await sendAndLeave(page, composer, "slow hello")
  await expect(
    page.getByRole("region", { name: "New", exact: true })
  ).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await expect.poll(notes).toBeGreaterThan(0)
})

test("[sound] in look.toml chooses the sounds: off is silence", async () => {
  window = await startWindow({ look: '[sound]\nfamily = "off"\n' })
  const { page } = window
  const { composer } = await draftTask(window)
  const notes = await countNotes(page)
  await sendAndLeave(page, composer, "slow hello")
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await page.waitForTimeout(500)
  expect(await notes()).toBe(0)
})

test("a Thread that finishes out of sight shows a toast, and it goes there", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")

  const calls = page.getByRole("region", { name: "Notifications" })
  const toast = calls.getByRole("listitem").filter({ hasText: "slow hello" })
  await expect(toast).toContainText("Done")
  await page.screenshot({ path: "test-results/23-toast.png" })

  await toast.getByRole("button", { name: "Open" }).click()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(toast).toBeHidden()
  // Seen: the sidebar's mark settles.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeHidden()
})

test("a Task at work as this machine's engine dies is told of once it is back, and one done before is not told again (#3728)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "wait here")
  await send(window, "hello")
  const toast = (title: string) =>
    toastsOf(page).getByRole("listitem").filter({ hasText: title })
  await expect(toast("hello")).toBeVisible()
  await expect(toast("hello")).toHaveCount(0, { timeout: 30_000 })

  const first = window.engine()!
  process.kill(first, "SIGKILL")
  await expect(toast("wait here")).toBeVisible({ timeout: 30_000 })
  // Nor with what the engine says next.
  await send(window, "another")
  await expect(toast("another")).toBeVisible()
  await expect(toast("hello")).toHaveCount(0)
})

test("a click anywhere on a toast does what its button does (ADR 0056)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")

  const calls = page.getByRole("region", { name: "Notifications" })
  const toast = calls.getByRole("listitem").filter({ hasText: "slow hello" })
  await toast.getByText("Done").click()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(toast).toBeHidden()
})

test("a second Question of a Task is told of as it is asked, by a toast of its own, and each goes as it is answered (#3760)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "hello")
  const task = threadNamed(window, "hello")!.id
  const asks = (title: string) =>
    call(window, "agents.ask", {
      task,
      title,
      about: "The plan has both.",
      choices: [{ name: "Yes" }, { name: "No" }],
    })
  const calls = toastsOf(page)
  const toast = (title: string) =>
    calls.getByRole("listitem").filter({ hasText: title })

  asks("Keep the old rows?")
  await expect(toast("Keep the old rows?")).toBeVisible()
  asks("Push it now?")
  await expect(toast("Push it now?")).toBeVisible()
  await expect(toast("Keep the old rows?")).toHaveCount(1)
  // Spread, both are read: a pile shows the newest whole.
  await calls.getByRole("listitem").first().hover()
  await page.screenshot({ path: "test-results/23-toast-two-questions.png" })
  // Its row is one, and says the first.
  const row = sidebarOf(page).getByRole("option", { name: /^hello/ })
  await expect(row).toHaveCount(1)
  await expect(row).toContainText("Keep the old rows?")

  // The first answered elsewhere, its toast goes and the second's stays.
  call(window, "agents.answer", {
    item: threadNamed(window, "hello")!.asking![0]!.item,
    choice: "accept",
    values: { answer: "1" },
  })
  await expect(toast("Keep the old rows?")).toHaveCount(0)
  await expect(toast("Push it now?")).toBeVisible()
  await expect(row).toContainText("Push it now?")
})

test("a Question is answered from its toast, which stays until then (ADR 0056)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  // It ends its turn, and asks at once after it by itself: out of sight,
  // as the Person left with the message.
  await composer.fill("background asks")
  await composer.press("Enter")
  await page.keyboard.press("Alt+Enter")

  const calls = page.getByRole("region", { name: "Notifications" })
  const toast = calls.getByRole("listitem").filter({ hasText: "Asks you" })
  await expect(toast).toBeVisible()
  await expect(toast.getByRole("button", { name: "Reject" })).toBeVisible()
  await page.screenshot({ path: "test-results/23-toast-question.png" })
  await toast.getByRole("button", { name: "Allow", exact: true }).click()
  await expect(toast).toBeHidden()
  // Answered, it asks no more.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /background asks/ })
  ).not.toHaveAccessibleName(/, Asks, /)
})

test("Threads done while one's toast shows join it in one toast, a line each (ADR 0056)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(page.getByRole("region", { name: "slow hello" })).toBeVisible()
  await page.keyboard.press("Alt+Enter")
  const second = page
    .getByRole("region", { name: "New", exact: true })
    .getByRole("textbox", { name: "Message to Fake AI" })
  await expect(second).toBeFocused()
  await second.fill("slow again")
  await second.press("Enter")
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow again/ })
  ).toBeVisible()
  // Both finish out of sight, under a New Task.
  await page.keyboard.press("Alt+Enter")

  const calls = page.getByRole("region", { name: "Notifications", exact: true })
  const joined = calls.getByRole("listitem").filter({ hasText: "2 Tasks done" })
  await expect(joined).toContainText("slow hello")
  await expect(joined).toContainText("slow again")
  // Each shows once: in the joined toast, not in one of its own.
  await expect(
    calls.getByRole("listitem").filter({ hasText: "slow hello" })
  ).toHaveCount(1)
})

test("the bell shows the last toasts again, under Quiet, and Esc or a button closes them (ADR 0048, #4436)", async () => {
  window = await startWindow()
  const { page } = window
  const bell = page
    .getByRole("banner")
    .getByRole("button", { name: "Notifications" })
  const last = page.getByRole("region", { name: "The last notifications" })
  const { composer } = await draftTask(window)
  // Nothing yet.
  await bell.click()
  await expect(last).toContainText("Nothing yet")
  await page.keyboard.press("Escape")
  await expect(last).toBeHidden()

  await sendAndLeave(page, composer, "slow hello")
  const calls = page.getByRole("region", { name: "Notifications", exact: true })
  await expect(calls).toContainText("slow hello")
  // Shown again, it shows once: in the bell's card, not in the window's.
  await bell.click()
  await expect(last).toContainText("slow hello")
  const again = last
  await expect(calls).toBeHidden()
  await page.screenshot({ path: "test-results/23-bell.png" })
  await bell.click()
  await expect(last).toBeHidden()

  await bell.click()
  await again.getByRole("button", { name: "Open", exact: true }).click()
  await expect(last).toBeHidden()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
})

test("the bell shows a call told on the desktop too, and a [bar] without it hides it (ADR 0048)", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  await setInFront(page, false)
  await expect.poll(async () => (await desktopOf(app)).shown.length).toBe(1)
  await setInFront(page, true)
  await page
    .getByRole("banner")
    .getByRole("button", { name: "Notifications" })
    .click()
  await expect(
    page.getByRole("region", { name: "The last notifications" })
  ).toContainText("slow hello")
  await window.close()

  window = await startWindow({
    look: '[bar]\nright = ["terminal.ports"]\n',
  })
  await expect((await draftTask(window)).composer).toBeVisible()
  await expect(
    window.page
      .getByRole("banner")
      .getByRole("button", { name: "Notifications" })
  ).toBeHidden()
})

test("a Thread that finishes on screen makes its sound, and no toast", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  const notes = await countNotes(page)
  await composer.fill("slow hello")
  await composer.press("Enter")
  // The focus in Files, beside its Agent, which stays in sight. It goes
  // there once the Task started, which takes the focus to its message box.
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toBeVisible()
  await page.keyboard.press("Alt+KeyE")
  await expect(thread).toBeInViewport({ ratio: 0.5 })
  await expect(thread).not.toHaveAttribute("data-focused", "true")
  await expect.poll(notes).toBeGreaterThan(0)
  // A toast would be told with the sound (`tell`): a moment after it,
  // none has come.
  await page.waitForTimeout(1_000)
  await expect(
    page.getByRole("region", { name: "Notifications", exact: true })
  ).toBeHidden()
})

test("Alt+U goes to the Thread that calls", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")
  const calls = page.getByRole("region", { name: "Notifications", exact: true })
  await expect(
    calls.getByRole("listitem").filter({ hasText: "slow hello" })
  ).toBeVisible()

  await page.keyboard.press("Alt+U")
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(calls).toBeHidden()
})

test("a Thread that finishes behind another window sends a system notification, and its click goes there", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  await setInFront(page, false)

  // Its Pane has the focus, but the window is behind: it is not seen.
  await expect.poll(async () => (await desktopOf(app)).shown.length).toBe(1)
  const [notice] = (await desktopOf(app)).shown
  expect(notice).toMatchObject({
    title: "slow hello",
    body: "Done",
    answer: "Open",
    lasts: false,
  })
  expect(notice!.icon).toMatch(/^data:image\/png;base64,/)
  writeFileSync(
    "test-results/24-notice-icon.png",
    Buffer.from(notice!.icon!.split(",")[1]!, "base64")
  )
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const done = sidebar
    .getByRole("option", { name: /slow hello/ })
    .getByRole("img", { name: "Done" })
  await expect(done).toBeVisible()
  // Nor does its host, which every window reads, hold it seen (ADR 0096).
  const work = projectId(window, "Work")
  const listed = () =>
    JSON.parse(window.banda("call", "agents.tasks", "--project", work)).ok
      .tasks[0] as { seen?: string; latest: { turn: string } }
  expect(listed().seen).toBeUndefined()

  // The Person clicks it: the window is in front again, the Thread seen,
  // here and on its host.
  await setInFront(page, true)
  await clickNotice(app, notice!.key)
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(done).toBeHidden()
  await expect
    .poll(() => {
      const { seen, latest } = listed()
      return seen !== undefined && seen === latest.turn
    })
    .toBe(true)
  // Seen, its notice is taken back.
  await expect
    .poll(async () => (await desktopOf(app)).withdrawn)
    .toContain(notice!.key)
})

test("the desktop's Do Not Disturb leaves only the Marks", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  const notes = await countNotes(page)
  await setQuiet(app, true)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  await setInFront(page, false)
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await page.waitForTimeout(500)
  expect((await desktopOf(app)).shown).toEqual([])
  expect(await notes()).toBe(0)
})

test("[notify] in look.toml chooses where a call is told: always the desktop, never a toast", async () => {
  window = await startWindow({
    look: '[notify]\nsystem = "always"\nwindow = "off"\ndetail = false\n',
  })
  const { app, page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")

  // The window is in front, the Thread out of sight: a notice, no toast.
  await expect.poll(async () => (await desktopOf(app)).shown.length).toBe(1)
  expect((await desktopOf(app)).shown[0]).toMatchObject({
    title: "slow hello",
    body: "Done",
  })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await expect(page.getByRole("region", { name: "Notifications" })).toBeHidden()
})
