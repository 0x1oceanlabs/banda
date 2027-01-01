import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  agentCalls,
  atDoor,
  bandaMenu,
  besideTab,
  call,
  cardTab,
  cardTask,
  detailsOf,
  draftTask,
  drawerTask,
  git,
  newTile,
  nextCard,
  offered,
  passOf,
  projectId,
  setInFront,
  startWindow,
  threadNamed,
  type Window,
  PNG_1X1,
  PNG_3X2,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("the Diff shows a Project's changes by scope, as T3 Code's, and reads again as the window comes back", async () => {
  window = await startWindow()
  const { page, dir } = window
  await expect((await cardTask(window)).composer).toBeVisible()

  // The Project's folder: a branch off main with a commit, then work not
  // yet committed, one file of it staged and one new.
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(
    join(folder, "app.ts"),
    "export const a = 1\nexport const b = 2\n"
  )
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  git(folder, "switch", "-qc", "feature")
  writeFileSync(
    join(folder, "app.ts"),
    "export const a = 1\nexport const b = 3\n"
  )
  git(folder, "commit", "-qam", "Make b three")
  writeFileSync(join(folder, "staged.ts"), "export const s = true\n")
  git(folder, "add", "staged.ts")
  writeFileSync(join(folder, "new.test.ts"), "test()\n")

  const launcher = await newTile(page)
  await expect(launcher).toHaveAttribute("data-focused", "true")
  // The Diff is offered once the launcher knows the engine runs git.
  await expect(launcher.getByRole("button", { name: /Diff/ })).toBeVisible()
  await offered(launcher, /Diff/).click()
  const diff = page.getByRole("region", { name: "Diff" })
  await expect(diff).toBeVisible()

  // Changes: the branch against main, uncommitted work too.
  const scope = diff.getByRole("button", { name: "Scope" })
  await expect(scope).toHaveText("Changes")
  await expect(diff.getByRole("button", { name: "Base" })).toHaveText("vs main")
  // Its header sums them: how many files, lines added and removed.
  await expect(diff.locator("header")).toContainText("3 files·+3−1")
  // A Pane this narrow has no tree, till the Person shows it.
  const tree = diff.getByRole("button", { name: "Show file tree" })
  await expect(tree).toHaveAttribute("aria-pressed", "false")
  await expect(diff.getByRole("button", { name: "Refresh" })).toBeVisible()
  await tree.click()
  const files = diff.getByRole("tree")
  // A file's header in the view, by its path.
  const header = (path: string) => diff.getByText(path, { exact: true })
  for (const path of ["app.ts", "staged.ts", "new.test.ts"])
    await expect(files.getByRole("treeitem", { name: path })).toBeVisible()
  // Files open folded, as T3 Code's; all of them open at once.
  await diff.getByRole("button", { name: "Expand all files" }).click()
  await expect(diff.getByText("export const b = 3")).toBeVisible()
  await page.screenshot({ path: "test-results/git-diff-changes.png" })
  await diff.getByRole("button", { name: "Split" }).click()
  await expect(diff.getByRole("button", { name: "Stacked" })).toBeVisible()
  await page.screenshot({ path: "test-results/git-diff-split.png" })

  // Staged: what a commit would take.
  await scope.click()
  await page.getByRole("menuitemradio", { name: /Staged/ }).click()
  await expect(scope).toHaveText("Staged")
  await expect(header("staged.ts")).toBeVisible()
  await expect(diff.getByText("app.ts")).toHaveCount(0)

  // A commit of the branch, from the submenu.
  await scope.click()
  await page.getByRole("menuitem", { name: "Commits" }).hover()
  await page.getByRole("menuitem", { name: /Make b three/ }).click()
  await expect(scope).toHaveText("Make b three")
  await expect(header("app.ts")).toBeVisible()
  await expect(diff.getByText("staged.ts")).toHaveCount(0)
  await page.screenshot({ path: "test-results/git-diff-commit.png" })

  // Uncommitted, tests hidden; then a file written outside shows as the
  // window comes back.
  await scope.click()
  await page.getByRole("menuitemradio", { name: /Uncommitted/ }).click()
  await expect(scope).toHaveText("Uncommitted")
  await diff.getByRole("button", { name: "Diff options" }).click()
  await page
    .getByRole("menuitemcheckbox", { name: "Hide tests and mocks" })
    .click()
  await page.keyboard.press("Escape")
  await expect(diff.getByText("new.test.ts")).toHaveCount(0)
  writeFileSync(join(folder, "later.ts"), "export const later = 1\n")
  await setInFront(page, false)
  await setInFront(page, true)
  await expect(header("later.ts")).toBeVisible()

  // A commit from a terminal shows too, as the folder's status changes.
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "Later")
  await expect(header("later.ts")).toHaveCount(0, { timeout: 10_000 })
})

test("the Diff scrolls under the wheel, as its own view, not only its file tree", async () => {
  window = await startWindow()
  const { page, dir } = window
  await expect((await cardTask(window)).composer).toBeVisible()

  // Changes far taller than the Pane.
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  const body = (n: number) =>
    Array.from({ length: 80 }, (_, i) => `export const v${i} = ${n}\n`).join("")
  for (let f = 0; f < 6; f++) writeFileSync(join(folder, `f${f}.ts`), body(1))
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  for (let f = 0; f < 6; f++) writeFileSync(join(folder, `f${f}.ts`), body(2))

  const launcher = await newTile(page)
  await expect(launcher.getByRole("button", { name: /Diff/ })).toBeVisible()
  await expect(launcher).toHaveAttribute("data-focused", "true")
  await offered(launcher, /Diff/).click()
  const diff = page.getByRole("region", { name: "Diff" })
  await expect(diff.locator("header")).toContainText("6 files")
  await diff.getByRole("button", { name: "Expand all files" }).click()

  // The view is what scrolls: the wheel over the code moves it.
  // (The view takes tabindex -1 as it sets itself up.)
  const view = diff.locator("[tabindex='-1']:has(diffs-container)").first()
  await expect(view).toHaveCSS("overflow-y", "auto")
  const box = (await view.boundingBox())!
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await expect(async () => {
    await page.mouse.wheel(0, 400)
    expect(await view.evaluate((element) => element.scrollTop)).toBeGreaterThan(
      0
    )
  }).toPass()
})

test("a turn's Diff is all the turn changed, its shell's work too, from git's checkpoints", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card: thread, composer } = await cardTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "notes.md"), "one\ntwo\nthree\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")

  // Its tool edits notes.md; its shell makes made.txt, which no tool
  // call tells of.
  await composer.fill("edit on disk")
  await composer.press("Enter")
  await expect(
    thread.getByText("I edited notes.md and ran a script.")
  ).toBeVisible()
  const changed = thread.getByRole("region", { name: "Changed files" })
  await expect(changed).toContainText("Edited 1 file")
  await changed.getByRole("button", { name: /Changes in notes\.md/ }).click()
  const diff = page.getByRole("region", { name: "Diff" })
  await expect(diff.getByRole("button", { name: "Scope" })).toHaveText(
    "edit on disk"
  )
  await diff.getByRole("button", { name: "Show file tree" }).click()
  const files = diff.getByRole("tree")
  for (const path of ["notes.md", "made.txt"])
    await expect(files.getByRole("treeitem", { name: path })).toBeVisible()
  // It opens at the file it was opened on, its lines in sight.
  await expect(
    diff
      .locator("[data-line-number-content]")
      .getByText("2", { exact: true })
      .first()
  ).toBeInViewport()
  await files.getByRole("treeitem", { name: "made.txt" }).click()
  await expect(diff.getByText("by the shell")).toBeVisible()
  await page.screenshot({ path: "test-results/git-diff-turn.png" })

  // What the Person writes after the turn is no part of it.
  writeFileSync(join(folder, "later.md"), "later\n")
  await setInFront(page, false)
  await setInFront(page, true)
  await expect(files.getByRole("treeitem", { name: "made.txt" })).toBeVisible()
  await expect(files.getByRole("treeitem", { name: "later.md" })).toHaveCount(0)
})

/** Work's Copies: each its name, and its folder whole. */
const copiesOfWork = () =>
  call(window, "projects.copies", {
    project: projectId(window, "Work"),
  }) as { name: string; folder: string }[]

/** Work's one Copy. */
const copyOfWork = () => copiesOfWork()[0]!

/** Starts the Task of `thread` in a Copy of its own, as the line of its
 * Project's menu chooses, by a first message; the Copy. */
async function worksInACopy(page: Page, thread: Locator, composer: Locator) {
  const project = thread.getByRole("button", { name: "Project: Work" })
  await project.click()
  await page.getByRole("menuitem", { name: /^Works in/ }).click()
  await page.getByRole("menuitemradio", { name: /^A copy of its own/ }).click()
  await expect(project.locator("[data-copy]")).toBeVisible()
  await composer.fill("remember apples")
  await composer.press("Enter")
  await expect(thread.getByText("I will remember apples.")).toBeVisible()
  return copyOfWork()
}

test("the name in Edited files opens the Task's Copy even with a namesake in the Project", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "notes.md"), "# Project notes\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  const copy = await worksInACopy(page, thread, composer)
  await composer.fill("edit on disk")
  await composer.press("Enter")
  const card = thread.getByRole("region", { name: "Changed files" })
  const name = card.getByRole("button", { name: "Open notes.md" })
  await expect(name).toHaveAttribute("title", join(copy.folder, "notes.md"))
  await name.click()
  const file = page.getByRole("region", { name: "notes.md", exact: true })
  await expect(file).toContainText("three")
  await expect(file).not.toContainText("Project notes")
})

test("a picture in a reply of a Task in a Copy is the Copy's, in the Task and in Quick Look (#3349)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  // Each folder's who.png is its own size: the Project's 1×1, the Copy's
  // 3×2.
  writeFileSync(join(folder, "who.png"), Buffer.from(PNG_1X1, "base64"))
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")

  const { folder: there } = await worksInACopy(page, thread, composer)
  writeFileSync(join(there, "who.png"), Buffer.from(PNG_3X2, "base64"))
  await composer.fill("![who](who.png)")
  await composer.press("Enter")
  const wide = (picture: Locator) =>
    expect
      .poll(() =>
        picture.evaluate((image: HTMLImageElement) => image.naturalWidth)
      )
      .toBe(3)
  await wide(thread.locator('[data-quotable] img[alt="who"]'))
  await thread.getByRole("button", { name: "Quick Look who" }).last().click()
  await wide(page.locator("[data-peek]").getByRole("img", { name: "who.png" }))
})

test("a file opened from a Task in a Copy is the Copy's, and its header names the Copy before the folder, as the Task's own does only in its card (#3903, #5839)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  mkdirSync(join(folder, "src"))
  writeFileSync(join(folder, "src/whose.txt"), "the Project's\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")

  const copy = await worksInACopy(page, thread, composer)
  const head = thread.locator("header")
  await head.locator("[data-where]").hover()
  await expect(
    page.locator('[data-slot="hover-card-content"]').last()
  ).toContainText(`In a copy, ${copy.name}`)
  await expect(head).not.toContainText(copy.name)
  writeFileSync(join(copy.folder, "src/whose.txt"), "the Copy's\n")
  await composer.fill("See `src/whose.txt:1`.")
  await composer.press("Enter")
  const chip = thread.locator("[data-quotable] a[data-file][data-kind=code]")
  await chip.last().click({ button: "right" })
  await page
    .getByRole("menu", { name: "Task" })
    .getByRole("menuitem", { name: "Quick Look" })
    .click()
  const peek = page.locator("[data-peek]")
  await expect(peek.getByText("the Copy's")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(peek).toHaveCount(0)

  await chip.last().click()
  const file = page.getByRole("region", { name: "whose.txt", exact: true })
  await expect(file.getByText("the Copy's")).toBeVisible()
  await expect(file.locator("header")).toContainText(`${copy.name} · src`)
  await page.screenshot({ path: "test-results/file-of-a-copy.png" })
})

/** `head`'s signs say in their card that its Task works in the Copy
 * `name`, which the head itself does not name. */
async function saysCopy(head: Locator, name: string) {
  const its = head.page().locator('[data-slot="hover-card-content"]')
  // The pointer comes again if no card opens: put once, still, on a head
  // drawn that moment, it opened none 2 times in 36.
  await expect(async () => {
    await head.page().mouse.move(0, 0)
    await head.locator("[data-where]").hover()
    await expect(its.last()).toContainText(`In a copy, ${name}`, {
      timeout: 3000,
    })
  }).toPass()
  // Gone with the pointer, so it lies over nothing clicked next.
  await head.page().mouse.move(0, 0)
  await expect(its).toHaveCount(0)
  // The name is the card's alone.
  await expect(head).not.toContainText(name)
  await expect(head).not.toContainText("Work")
}

/** A Task in a Copy of Work, which is a repository. */
async function taskInACopy() {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "notes.md"), "# Notes\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  return { thread, copy: await worksInACopy(page, thread, composer) }
}

test("a Task popped out of the window says its Copy in the card of its head's signs (#5840)", async () => {
  test.skip(atDoor(), "it waits for a window of Electron's")
  const { copy } = await taskInACopy()
  const going = window.app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await saysCopy(popped.locator("header").first(), copy.name)
})

test("an Arc in a Copy says so in the card of its head's signs, and so does a Task beside it; in the drawer a Task has its sign, and an Arc in the folder none (#5840)", async () => {
  const { thread, copy } = await taskInACopy()
  const { page } = window

  // The Arc in it: its sign shows, as nothing else has the card.
  const arc = { dir: await passOf(window) }
  const task = threadNamed(window, "remember apples")!.id
  call(window, "agents.make_arc", { task, arc: true })
  const head = thread.locator("header")
  await expect(head.locator("[data-head-mark=arc]")).toBeVisible()
  await expect(
    head.getByRole("img", { name: "Work", exact: true })
  ).toBeVisible()
  await saysCopy(head, copy.name)

  // A Task it leads, in a Copy of its own, as a tab beside it.
  const sent = await agentCalls(arc, "send", {
    harness: "fake",
    text: "Fix the build",
    copy: true,
  })
  expect(sent.isError).toBeFalsy()
  const card = page.locator("[data-next-card]")
  // Its row stands still once it is done: as it ends it goes to Done.
  await card
    .getByRole("region", { name: "Done", exact: true })
    .locator("[data-led]", { hasText: "Fix the build" })
    .click()
  const beside = card.getByRole("region", { name: "Fix the build" })
  const its = copiesOfWork().find(({ name }) => name !== copy.name)!.name
  await saysCopy(beside.locator("header"), its)

  // One in the drawer, and an Arc in the Project's folder.
  const { drawer, composer: box } = await drawerTask(window)
  await box.fill("hello")
  await box.press("Enter")
  await expect(drawer.getByText("You said: hello")).toBeVisible()
  const top = drawer.locator("header")
  await expect(
    top.getByRole("img", { name: "Work", exact: true })
  ).toBeVisible()
  await expect(top).not.toContainText("Work")
  call(window, "agents.make_arc", {
    task: threadNamed(window, "hello")!.id,
    arc: true,
  })
  await expect(top.locator("[data-head-mark=arc]")).toBeVisible()
  await expect(top.getByRole("img", { name: "Work", exact: true })).toHaveCount(
    0
  )
})

test("Edit from here puts a Copy's files back as they were before the message, with its box ticked (ADR 0153)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "notes.md"), "one\ntwo\nthree\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")

  const { folder: there } = await worksInACopy(page, thread, composer)
  await composer.fill("edit on disk")
  await composer.press("Enter")
  await expect(
    thread.getByText("I edited notes.md and ran a script.")
  ).toBeVisible()
  expect(readFileSync(join(there, "notes.md"), "utf8")).toBe("one\n2\nthree\n")
  expect(existsSync(join(there, "made.txt"))).toBe(true)

  // The line counts what goes back, and the box is off until ticked.
  const edit = thread.getByRole("button", { name: "Edit from here" }).last()
  await expect(edit).toBeEnabled()
  await edit.focus()
  await edit.press("Enter")
  const asking = page.getByRole("dialog", { name: "Edit from here?" })
  await expect(asking).toContainText(
    "Its copy goes back to how it was before this message: 2 files changed since."
  )
  const box = asking.getByRole("checkbox", { name: "Revert files too" })
  await expect(box).not.toBeChecked()
  await box.check()
  await page.screenshot({ path: "test-results/edit-from-here-files.png" })
  await asking.getByRole("button", { name: "Edit from here" }).click()

  // The files the turn changed are as they were, the one it made gone;
  // the Project's folder was never touched, and the text is in the box.
  await expect(composer).toHaveText("edit on disk")
  await expect
    .poll(() => readFileSync(join(there, "notes.md"), "utf8"))
    .toBe("one\ntwo\nthree\n")
  expect(existsSync(join(there, "made.txt"))).toBe(false)
  expect(readFileSync(join(folder, "notes.md"), "utf8")).toBe(
    "one\ntwo\nthree\n"
  )
  expect(git(folder, "status", "--porcelain")).toBe("")
  await expect(thread.getByText("I will remember apples.")).toBeVisible()
})

test("a turn's Diff shows what it changed outside the Project's folder, from its tool calls", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card: thread, composer } = await cardTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "readme.md"), "work\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")

  // Its tool edits /work/notes.md, outside the folder, as an Agent edits
  // in a worktree beside it: the turn's checkpoints change nothing.
  await composer.fill("edit the notes")
  await composer.press("Enter")
  await expect(thread.getByText("I edited notes.md.")).toBeVisible()
  const changed = thread.getByRole("region", { name: "Changed files" })
  await changed.getByRole("button", { name: "Review" }).click()
  const diff = page.getByRole("region", { name: "Diff" })
  await expect(diff.getByRole("button", { name: "Scope" })).toHaveText(
    "edit the notes"
  )
  await expect(diff.getByText("1 file")).toBeVisible()
  await expect(diff.getByText("/work/notes.md")).toBeVisible()
  // Its files open folded, as T3 Code's.
  await diff.getByRole("button", { name: "Expand", exact: true }).click()
  await expect(diff.getByText("two", { exact: true })).toBeVisible()
  await expect(diff.getByText("four", { exact: true })).toBeVisible()
  await page.screenshot({ path: "test-results/git-diff-turn-outside.png" })
})

test("Next commit keeps hunks in place and commits just the selection", async () => {
  window = await startWindow()
  const { page, dir } = window
  await cardTask(window)
  const folder = join(dir, "root", "Work")
  const ten = Array.from({ length: 10 }, (_, n) => `line ${n + 1}\n`).join("")
  git(folder, "init", "-q", "-b", "main")
  // The engine commits with the repository's identity, outside the git helper.
  git(folder, "config", "user.name", "Roma")
  git(folder, "config", "user.email", "roma@banda.so")
  const file = join(folder, "ten.txt")
  writeFileSync(file, ten)
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  const second = ten.replace("line 10", "line  10")
  writeFileSync(file, second.replace("line 1", "line ONE"))
  const launcher = await newTile(page)
  await offered(launcher, /Diff/).click()
  const diff = page.getByRole("region", { name: "Diff" })
  const scope = diff.getByRole("button", { name: "Scope" })
  const next = async () => {
    await scope.click()
    await page.getByRole("menuitemradio", { name: /Next commit/ }).click()
  }
  await next()
  const message = diff.getByRole("textbox", { name: "Commit message" })
  await message.fill("Change the last line")
  const button = diff.getByRole("button", { name: /Commit staged/ })
  await expect(button).toBeDisabled()
  const toggle = (name: string) =>
    diff.getByRole("checkbox", { name, exact: true }).click()
  await toggle("Stage ten.txt change 2")
  await expect(diff.locator('[data-kind="added"]').last()).toContainText(
    "line  10"
  )
  await expect(diff.getByText("line ONE")).toBeVisible()
  await expect(button).toHaveText("Commit staged (1)")
  await expect(diff).toContainText("1 left out")
  expect(git(folder, "show", ":ten.txt")).toBe(second)
  await expect(
    diff.getByRole("checkbox", { name: "Stage ten.txt", exact: true })
  ).toHaveAttribute("aria-checked", "mixed")
  await toggle("Stage ten.txt")
  await expect(button).toHaveText("Commit staged (2)")
  await toggle("Unstage ten.txt")
  await expect(button).toHaveText("Commit staged (0)")
  await toggle("Stage ten.txt change 2")
  await expect(button).toBeEnabled()
  await diff.getByRole("button", { name: "Staged diff" }).click()
  await expect(scope).toHaveText("Staged")
  // The link must include whitespace even when normal comparisons hide it.
  await expect(diff.locator("header")).toContainText("1 file")
  await next()
  await expect(message).toHaveValue("Change the last line")
  await button.click()
  await expect.poll(() => git(folder, "show", "HEAD:ten.txt")).toBe(second)
  expect(git(folder, "log", "-1", "--format=%s").trim()).toBe(
    "Change the last line"
  )
  expect(git(folder, "status", "--porcelain").trimEnd()).toBe(" M ten.txt")
  await expect(message).toHaveValue("")
  await expect(diff.getByText("line ONE")).toBeVisible()
  await expect(diff.locator('[data-kind="added"]')).toHaveCount(1)
})

test("Next commit drops loaded previews when the staged selection changes beyond the patch limit", async () => {
  window = await startWindow()
  const { page, dir } = window
  await cardTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  git(folder, "commit", "--allow-empty", "-qm", "First")
  // The first file exceeds the initial 120 KB patch. Changing the
  // second file leaves both that patch and the line counts identical.
  writeFileSync(join(folder, "a.txt"), "long line".repeat(15000) + "\n")
  const name = join(folder, "b.txt")
  writeFileSync(name, "First version\n")
  git(folder, "add", "-A")
  const launcher = await newTile(page)
  await offered(launcher, /Diff/).click()
  const diff = page.getByRole("region", { name: "Diff" })
  await diff.getByRole("button", { name: "Scope" }).click()
  await page.getByRole("menuitemradio", { name: /Next commit/ }).click()
  const load = diff
    .getByRole("figure", { name: /b.txt/ })
    .getByRole("button", { name: "Load" })
  await load.click()
  await expect(diff.getByText("First version")).toBeVisible()
  writeFileSync(name, "Other version\n")
  git(folder, "add", "b.txt")
  await diff.getByRole("button", { name: "Refresh" }).click()
  await expect(diff.getByText("First version")).toHaveCount(0)
  await load.click()
  await expect(diff.getByText("Other version")).toBeVisible()
})

test("the Diff stages, unstages and reverts a hunk, a file and all, as the Codex app's", async () => {
  window = await startWindow()
  const { page, dir } = window
  await expect((await cardTask(window)).composer).toBeVisible()

  // A file changed at both ends, another changed, and one untracked.
  const folder = join(dir, "root", "Work")
  const ten = Array.from({ length: 10 }, (_, n) => `line ${n + 1}`)
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "ten.txt"), ten.join("\n") + "\n")
  writeFileSync(join(folder, "b.txt"), "bee\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  const changed = [...ten]
  changed[0] = "line ONE"
  changed[9] = "line TEN"
  writeFileSync(join(folder, "ten.txt"), changed.join("\n") + "\n")
  writeFileSync(join(folder, "b.txt"), "BEE\n")
  writeFileSync(join(folder, "new.txt"), "new\n")
  const status = () => git(folder, "status", "--porcelain").trimEnd()

  const launcher = await newTile(page)
  await expect(launcher).toHaveAttribute("data-focused", "true")
  await expect(launcher.getByRole("button", { name: /Diff/ })).toBeVisible()
  await offered(launcher, /Diff/).click()
  const diff = page.getByRole("region", { name: "Diff" })
  const scope = diff.getByRole("button", { name: "Scope" })
  await scope.click()
  await page.getByRole("menuitemradio", { name: /Unstaged/ }).click()
  await expect(scope).toHaveText("Unstaged")
  await expect(diff.locator("header")).toContainText("3 files")
  await diff.getByRole("button", { name: "Expand all files" }).click()

  // A hunk shows what it can do as the pointer is on it: its first is
  // staged, the other stays.
  await diff.getByText("line ONE").hover()
  const stageHunk = diff.getByRole("button", { name: "Stage this hunk" })
  // Only the hunk under the pointer shows it.
  await expect(stageHunk).toHaveCount(1)
  await page.screenshot({ path: "test-results/git-diff-hunk.png" })
  await stageHunk.click()
  await expect.poll(status).toContain("MM ten.txt")
  await expect(diff.getByText("line ONE")).toHaveCount(0)
  await expect(diff.getByText("line TEN")).toBeVisible()

  // A file's Revert asks first; the untracked one goes.
  await diff.getByRole("button", { name: "Revert new.txt" }).click()
  const ask = page.getByRole("dialog", { name: "Revert new.txt?" })
  await expect(ask).toContainText("can't be undone")
  await page.screenshot({ path: "test-results/git-diff-revert.png" })
  await ask.getByRole("button", { name: "Revert" }).click()
  await expect.poll(status).not.toContain("new.txt")

  // Stage all; then Staged unstages a file.
  await diff.getByRole("button", { name: "Stage all" }).click()
  await expect(diff.getByText("Everything changed is staged.")).toBeVisible()
  await scope.click()
  await page.getByRole("menuitemradio", { name: /Staged/ }).click()
  await expect(scope).toHaveText("Staged")
  await diff.getByRole("button", { name: "Unstage b.txt" }).click()
  await expect.poll(status).toBe(" M b.txt\nM  ten.txt")
})

test("a Task's details show the branch and its changes, as T3 Code's, and open the Diff on them", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card: thread, composer } = await cardTask(window)
  const toggle = thread.getByRole("button", { name: "Details" })
  const card = detailsOf(page)

  // A folder that is no repository has one row: Initialize Git.
  await toggle.click()
  const init = card.getByRole("button", { name: "Initialize Git" })
  await expect(init).toBeVisible()
  await page.screenshot({ path: "test-results/git-details-init.png" })
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(card).toBeHidden()

  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  writeFileSync(
    join(folder, "app.ts"),
    "export const a = 2\nexport const b = 3\n"
  )
  writeFileSync(join(folder, "new.ts"), "export const c = 4\n")

  // Ctrl+Shift+B opens it too; it follows the folder as it changes.
  // Changes is what a commit would take, the new file and its line too.
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(card.getByText("main", { exact: true })).toBeVisible()
  await expect(card.getByRole("button", { name: /^Changes/ })).toHaveText(
    "Changes+3−1"
  )
  await expect(card.getByRole("button", { name: /^2 files/ })).toBeVisible()
  await page.screenshot({ path: "test-results/git-details-changes.png" })

  // Commit… asks first, and the Task's Harness writes the message.
  await card.getByRole("button", { name: "More git actions" }).click()
  await page.getByRole("menuitem", { name: "Commit…" }).click()
  const commit = page.getByRole("dialog", { name: "Commit to main" })
  await expect(
    commit.getByRole("textbox", {
      name: "Message (optional) — Fake AI writes it",
    })
  ).toBeVisible()
  for (const path of ["app.ts", "new.ts"])
    await expect(
      commit.getByRole("checkbox", { name: `Commit ${path}` })
    ).toBeChecked()
  await expect(
    commit.getByRole("button", { name: "Commit 2 files" })
  ).toBeEnabled()
  await page.screenshot({ path: "test-results/git-details-commit.png" })
  await commit.getByRole("button", { name: "Cancel" }).click()
  await expect(commit).toBeHidden()
  await expect(card).toBeVisible()

  // A Task wide enough to hold it beside the messages has it at its
  // top right, open until the Person hides it.
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(card).toBeHidden()
  await page.setViewportSize({ width: 1900, height: 900 })
  await toggle.click()
  const aside = thread.getByRole("complementary", { name: "Details" })
  await expect(aside.getByText("main", { exact: true })).toBeVisible()
  await expect(toggle).toHaveAttribute("aria-pressed", "true")
  await page.screenshot({ path: "test-results/git-details-wide.png" })
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(aside).toBeHidden()
  await toggle.click()
  await expect(aside).toBeVisible()

  // Its row opens Next commit beside the Task.
  await aside.getByRole("button", { name: /^2 files/ }).click()
  const diff = await besideTab(page, "Diff")
  await expect(diff.getByRole("button", { name: "Scope" })).toHaveText(
    "Next commit"
  )
  await expect(diff).toContainText("2 files")
  await expect(diff.getByText("export const c = 4")).toBeVisible()

  // With the Diff beside, the details are a tab of the side panel; once
  // all is committed, Changes says so and the row goes.
  await cardTab(page, "Details").click()
  const panel = page.getByRole("tabpanel", { name: "Details" })
  const row = panel.getByTitle("Choose changes for the next commit")
  await expect(row).toHaveText(/^2 files/)
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "Second")
  await expect(panel.getByRole("button", { name: /^Changes/ })).toHaveText(
    /no changes$/
  )
  await expect(row).toHaveCount(0)
})

test("a new Task has its details from its first message on, and hidden at once they stay hidden as it gets its title (#4064; ADR 0231)", async () => {
  window = await startWindow()
  const { page } = window
  await page.setViewportSize({ width: 1900, height: 900 })
  const { composer } = await draftTask(window)
  const card = nextCard(page)
  const aside = card.getByRole("complementary", { name: "Details" })
  await composer.fill("hello")
  await expect(aside).toHaveCount(0)
  await composer.press("Enter")
  await expect(aside).toBeVisible()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(aside).toBeHidden()
  await expect(card.getByText("You said: hello")).toBeVisible()
  await expect(card.getByRole("region", { name: "hello" })).toBeVisible()
  await expect(aside).toBeHidden()
  const toggle = card.getByRole("button", { name: "Details" })
  await expect(toggle).toHaveAttribute("aria-pressed", "false")
})

test("the git button commits every change with the message the Thread's Harness wrote, and pushes, asking first on main", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card: thread, composer } = await cardTask(window)
  const folder = join(dir, "root", "Work")
  const remote = join(dir, "remote.git")
  git(dir, "init", "-q", "--bare", "--initial-branch=main", remote)
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  // The engine commits as the folder's git says, as for the Person.
  git(folder, "config", "user.name", "Roma")
  git(folder, "config", "user.email", "roma@banda.so")
  git(folder, "remote", "add", "origin", remote)
  git(folder, "push", "-q", "-u", "origin", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 2\n")

  // A started Thread's Harness writes the message.
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  const card = detailsOf(page)
  const button = card.getByRole("button", { name: "Commit & push" })
  await expect(button).toBeVisible()
  await page.screenshot({ path: "test-results/git-button-ready.png" })

  // On main it asks first; a feature branch is named for the change.
  await button.click()
  const ask = page.getByRole("dialog", { name: "You're on main" })
  await expect(ask).toContainText(
    "Push straight to main, or put this change on a new branch first?"
  )
  await page.screenshot({ path: "test-results/git-button-main.png" })
  await ask.getByRole("button", { name: "New branch & push" }).click()
  await expect(card).toContainText("to origin/feature/change-app")
  await expect(card).toContainText("Change the app")
  await page.screenshot({ path: "test-results/git-button-done.png" })
  expect(git(remote, "log", "--format=%s", "feature/change-app")).toBe(
    "Change the app\nFirst\n"
  )
  // The card follows: the new branch, up to date, nothing to do.
  await expect(
    card.getByText("feature/change-app", { exact: true })
  ).toBeVisible()
  await expect(card.getByRole("button", { name: "Commit" })).toBeDisabled()
  // The Thread never showed the message's run.
  await expect(thread.getByText("You write concise")).toBeHidden()
  // It shows what the card did, which its Agent reads with its next
  // message.
  await expect(
    thread.getByText(
      /^Made the branch feature\/change-app, and committed 1 file on it: “Change the app” \(\w+\) · \d/
    )
  ).toBeVisible()
  await expect(
    thread.getByText(
      /^Pushed feature\/change-app to origin\/feature\/change-app, up to \w+ “Change the app” · \d/
    )
  ).toBeVisible()
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(card).toBeHidden()
  await page.screenshot({ path: "test-results/git-notice.png" })
  await composer.fill("what now")
  await composer.press("Enter")
  await expect(
    thread.getByText(
      /You said: Since your last turn, Banda told your Person this/
    )
  ).toBeVisible()
})

test("in a narrow window the question on main has all its buttons in reach", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card: thread, composer } = await cardTask(window)
  const folder = join(dir, "root", "Work")
  const remote = join(dir, "remote.git")
  git(dir, "init", "-q", "--bare", "--initial-branch=main", remote)
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  git(folder, "remote", "add", "origin", remote)
  git(folder, "push", "-q", "-u", "origin", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 2\n")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await page.setViewportSize({ width: 420, height: 800 })
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await detailsOf(page).getByRole("button", { name: "Commit & push" }).click()
  const ask = page.getByRole("dialog", { name: "You're on main" })
  await expect(ask).toBeVisible()
  const edge = (await ask.boundingBox())!
  for (const name of ["Cancel", "Push to main", "New branch & push"]) {
    const box = (await ask.getByRole("button", { name }).boundingBox())!
    expect(box.x + box.width, name).toBeLessThanOrEqual(edge.x + edge.width)
  }
  await page.screenshot({ path: "test-results/git-button-main-narrow.png" })
  await ask.getByRole("button", { name: "Cancel" }).click()
  await expect(ask).toBeHidden()
})

test("a commit that ends with the card out of sight says so in a toast", async () => {
  window = await startWindow()
  const { page, dir } = window
  const thread = await cardTask(window)
  await expect(thread.composer).toBeVisible()
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  git(folder, "config", "user.name", "Roma")
  git(folder, "config", "user.email", "roma@banda.so")
  writeFileSync(join(folder, "a.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  writeFileSync(join(folder, "a.ts"), "export const a = 2\n")
  // A hook that takes a while, so the card is closed before it ends.
  const hook = join(folder, ".git", "hooks", "pre-commit")
  writeFileSync(hook, "#!/bin/sh\nsleep 2\n")
  chmodSync(hook, 0o755)

  await thread.composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  const card = detailsOf(page)
  // A Thread begun commits by its Harness's words; ▾ → Commit… takes the
  // Person's.
  await card.getByRole("button", { name: "More git actions" }).click()
  await page.getByRole("menuitem", { name: "Commit…" }).click()
  const dialog = page.getByRole("dialog", { name: "Commit to main" })
  await dialog.getByRole("textbox", { name: /^Message/ }).fill("Change a")
  await dialog.getByRole("button", { name: "Commit 1 file" }).click()
  await expect(card).toContainText("Running pre-commit…")
  await thread.composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(card).toBeHidden()

  const toast = page
    .getByRole("region", { name: "Notifications" })
    .getByRole("listitem")
    .filter({ hasText: "Change a" })
  await expect(toast).toContainText(/Committed \w+/)
  await page.screenshot({ path: "test-results/git-toast.png" })
  expect(git(folder, "log", "-1", "--format=%s")).toBe("Change a\n")
})

test("Stop while the Thread's Harness writes the message stops it, and nothing is committed", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card: thread, composer } = await cardTask(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  // The fake agent waits, till it is stopped, for a prompt that says so.
  writeFileSync(join(folder, "app.ts"), "export const wait = 2\n")

  await expect(thread.getByText("You said: hello")).toBeVisible()
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  const card = detailsOf(page)
  await card.getByRole("button", { name: "Commit", exact: true }).click()
  const writing = card.getByRole("status").filter({ hasText: "writing" })
  await expect(writing).toContainText("Fake AI is writing the message…")
  await expect(writing).toContainText("1s")
  await page.screenshot({ path: "test-results/git-button-writing.png" })

  await writing.getByRole("button", { name: "Stop" }).click()
  await expect(writing).toBeHidden()
  await expect(
    card.getByRole("button", { name: "Commit", exact: true })
  ).toBeEnabled()
  await expect(card.getByRole("alert")).toHaveCount(0)
  expect(git(folder, "log", "--format=%s")).toBe("First\n")
  expect(git(folder, "status", "--porcelain")).toBe(" M app.ts\n")
})

test("the branch picker makes and switches branches, and ▾ commits chosen files with the Person's message and pushes", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card: thread, composer } = await cardTask(window)
  const folder = join(dir, "root", "Work")
  const remote = join(dir, "remote.git")
  git(dir, "init", "-q", "--bare", "--initial-branch=main", remote)
  git(folder, "init", "-q", "-b", "main")
  git(folder, "config", "user.name", "Roma")
  git(folder, "config", "user.email", "roma@banda.so")
  writeFileSync(join(folder, "a.ts"), "export const a = 1\n")
  writeFileSync(join(folder, "b.ts"), "export const b = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  git(folder, "remote", "add", "origin", remote)
  git(folder, "push", "-q", "-u", "origin", "main")
  git(folder, "push", "-q", "origin", "main:release")
  git(folder, "fetch", "-q", "origin")
  git(folder, "branch", "other")
  writeFileSync(join(folder, "a.ts"), "export const a = 2\n")
  writeFileSync(join(folder, "b.ts"), "export const b = 2\n")

  await expect(thread.getByText("You said: hello")).toBeVisible()
  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  const card = detailsOf(page)

  // The picker lists the branches here and the remote's in one list, a
  // remote's left out when one here has its name, as T3 Code's.
  await card.getByRole("button", { name: /^main/ }).click()
  const search = page.getByRole("textbox", { name: "Search branches" })
  await expect(search).toBeFocused()
  const options = page.getByRole("listbox")
  await expect(
    options.getByRole("option", { name: /main.*current/ })
  ).toBeVisible()
  await expect(options.getByRole("option", { name: "other" })).toBeVisible()
  await expect(
    options.getByRole("option", { name: /^origin\/release.*remote/ })
  ).toBeVisible()
  await expect(
    options.getByRole("option", { name: /^origin\/main/ })
  ).toHaveCount(0)
  await page.screenshot({
    path: "test-results/git-branches.png",
    animations: "disabled",
  })
  await options
    .getByRole("option", { name: "other" })
    .click({ button: "right" })
  await expect(
    page.getByRole("menuitem", { name: "Copy branch name" })
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(search).toBeFocused()
  // The keys move the choice, the current branch first.
  await search.press("ArrowDown")
  await expect(options.getByRole("option", { name: "other" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
  // Enter takes the first branch the words find, not a new one of them.
  await search.fill("oth")
  await expect(options.getByRole("option", { name: "other" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await expect(
    options.getByRole("option", { name: "Create branch “oth”" })
  ).toBeVisible()
  await search.press("Enter")
  await expect(card.getByRole("button", { name: /^other/ })).toBeVisible()
  expect(git(folder, "branch", "--show-current")).toBe("other\n")
  await expect(
    thread.getByText(
      "Switched to the branch other; the changes not committed went along"
    )
  ).toBeVisible()
  // Words no branch has make one of the name they make, the choice Enter
  // takes when nothing is listed, and switch to it, the changes along.
  await card.getByRole("button", { name: /^other/ }).click()
  await search.fill("feature/Menu")
  await expect(
    options.getByRole("option", { name: "Create branch “feature/menu”" })
  ).toHaveAttribute("aria-selected", "true")
  await search.press("Enter")
  await expect(
    card.getByRole("button", { name: /^feature\/menu/ })
  ).toBeVisible()
  expect(git(folder, "branch", "--show-current")).toBe("feature/menu\n")

  // ▾ → Commit…: b.ts left out, the Person's message.
  await card.getByRole("button", { name: "More git actions" }).click()
  await page.getByRole("menuitem", { name: "Commit…" }).click()
  const dialog = page.getByRole("dialog", { name: "Commit to feature/menu" })
  // Closed, it gives the focus back to the menu's button: its row is gone.
  await expect(dialog).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(dialog).toHaveCount(0)
  await expect(
    card.getByRole("button", { name: "More git actions" })
  ).toBeFocused()
  await card.getByRole("button", { name: "More git actions" }).click()
  await page.getByRole("menuitem", { name: "Commit…" }).click()
  await expect(
    dialog.getByRole("button", { name: "Commit 2 files" })
  ).toBeEnabled()
  await dialog.getByRole("checkbox", { name: "Commit b.ts" }).click()
  await expect(
    dialog.getByRole("checkbox", { name: "Commit b.ts" })
  ).not.toBeChecked()
  const message = dialog.getByRole("textbox", {
    name: "Message (optional) — Fake AI writes it",
  })
  await message.fill("Change a")
  // A file left out is an empty box; one focused by the keys has a ring
  // apart from it, in the light and the dark.
  await page.keyboard.press("Shift+Tab")
  await expect(
    dialog.getByRole("checkbox", { name: "Commit b.ts" })
  ).toBeFocused()
  const shot = { animations: "disabled" } as const
  await page.screenshot({ ...shot, path: "test-results/git-commit-dialog.png" })
  await dialog.screenshot({
    ...shot,
    path: "test-results/git-commit-dialog-light.png",
  })
  writeFileSync(join(dir, "config/look.toml"), 'mode = "dark"\n')
  await expect(page.locator("html")).toHaveClass(/dark/)
  await dialog.screenshot({
    ...shot,
    path: "test-results/git-commit-dialog-dark.png",
  })
  writeFileSync(join(dir, "config/look.toml"), "")
  await expect(page.locator("html")).not.toHaveClass(/dark/)
  // None taken, nothing to commit.
  await dialog.getByRole("checkbox", { name: "Commit a.ts" }).click()
  await expect(
    dialog.getByRole("button", { name: "Commit 0 files" })
  ).toBeDisabled()
  await dialog.getByRole("checkbox", { name: "Commit a.ts" }).click()
  await dialog.getByRole("button", { name: "Commit 1 file" }).click()
  await expect(card).toContainText("Change a")
  expect(git(folder, "log", "-1", "--format=%s", "--name-only")).toBe(
    "Change a\n\na.ts\n"
  )
  expect(git(folder, "status", "--porcelain")).toBe(" M b.ts\n")

  // Push runs at once from ▾: a branch never pushed goes to the remote.
  await card.getByRole("button", { name: "More git actions" }).click()
  await page.getByRole("menuitem", { name: "Push" }).click()
  await expect(card).toContainText("to origin/feature/menu")
  expect(git(remote, "log", "--format=%s", "feature/menu")).toBe(
    "Change a\nFirst\n"
  )
})

test("Alt+D shows the Diff beside the Thread and hides it, and Alt+Shift+G opens the branch picker, as T3 Code's Mod+D and Mod+Shift+G", async () => {
  window = await startWindow()
  const { page, dir } = window
  const thread = await cardTask(window)
  await expect(thread.composer).toBeVisible()
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  writeFileSync(join(folder, "app.ts"), "export const a = 2\n")

  // The details are closed: the key opens them, and the picker
  // in it, the search ready for the words.
  await thread.composer.click()
  await page.keyboard.press("Alt+Shift+KeyG")
  const search = page.getByRole("textbox", { name: "Search branches" })
  await expect(search).toBeFocused()
  await expect(
    page.getByRole("listbox").getByRole("option", { name: /^main/ })
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(search).toBeHidden()

  // Alt+D: the Project's Diff on its changes, beside the Thread; on the
  // Diff, Alt+D hides it.
  await thread.composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(detailsOf(page)).toBeHidden()
  await page.keyboard.press("Alt+KeyD")
  const diff = page.getByRole("region", { name: "Diff" })
  const scope = diff.getByRole("button", { name: "Scope" })
  await expect(scope).toHaveText("Changes")
  await expect(diff.getByText("app.ts").first()).toBeVisible()
  // On another scope it is still the Project's one Diff: the key goes to it.
  await scope.click()
  await page.getByRole("menuitemradio", { name: /Unstaged/ }).click()
  await expect(scope).toHaveText("Unstaged")
  await thread.composer.click()
  await page.keyboard.press("Alt+KeyD")
  await expect(diff).toHaveCount(1)
  await expect(diff).toHaveAttribute("data-focused", "true")
  await expect(scope).toHaveText("Unstaged")
  await page.keyboard.press("Alt+KeyD")
  await expect(diff).toBeHidden()

  // A wide Thread's card hidden by the Person shows again for the key.
  await page.setViewportSize({ width: 1900, height: 900 })
  const pane = thread.card
  const aside = pane.getByRole("complementary", { name: "Details" })
  await expect(aside).toBeHidden()
  await thread.composer.click()
  await page.keyboard.press("Alt+Shift+KeyG")
  await expect(aside).toBeVisible()
  await expect(search).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(search).toBeHidden()
  // Hidden and shown again, the card opens no picker of itself.
  await thread.composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(aside).toBeVisible()
  await expect(search).toBeHidden()

  // Both are in the Banda menu, as any action: Switch to another Git branch there opens
  // the focused Thread's picker, as its key does.
  await bandaMenu(page)
  await page.keyboard.type("switch branch")
  await expect(
    page.getByRole("option", { name: /Switch to another Git branch/ })
  ).toBeVisible()
  await page.keyboard.press("Enter")
  await expect(search).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(search).toBeHidden()
  await expect(aside).toBeVisible()
})

test("a branch diverged from its upstream neither syncs nor pulls, and says why, as T3 Code's", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const folder = join(dir, "root", "Work")
  const remote = join(dir, "remote.git")
  const theirs = join(dir, "theirs")
  git(dir, "init", "-q", "--bare", "--initial-branch=main", remote)
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "a.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  git(folder, "remote", "add", "origin", remote)
  git(folder, "push", "-q", "-u", "origin", "main")
  // Another's commit on the remote, and one of ours: ahead and behind.
  git(dir, "clone", "-q", remote, theirs)
  writeFileSync(join(theirs, "b.ts"), "export const b = 1\n")
  git(theirs, "add", "-A")
  git(theirs, "commit", "-qm", "Theirs")
  git(theirs, "push", "-q")
  writeFileSync(join(folder, "c.ts"), "export const c = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "Ours")
  git(folder, "fetch", "-q")

  await composer.click()
  await page.keyboard.press("Control+Shift+KeyB")
  const card = detailsOf(page)
  await expect(card.getByText("↑1 ↓1")).toBeVisible()
  const diverged = "Branch has diverged from upstream. Rebase or merge first."
  const sync = card.getByRole("button", { name: "Sync branch" })
  await expect(sync).toBeDisabled()
  await expect(card.locator(`[data-tip="${diverged}"]`)).toBeVisible()
  await card.getByRole("button", { name: "More git actions" }).click()
  const pull = page.getByRole("menuitem", { name: "Pull" })
  await expect(pull).toHaveAttribute("aria-disabled", "true")
  await expect(
    page.getByRole("menu").locator(`[data-tip="${diverged}"]`)
  ).toBeVisible()
})
