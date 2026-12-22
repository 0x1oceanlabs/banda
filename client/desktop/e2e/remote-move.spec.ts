/**
 * A Thread moves to a Project on another machine, and its engine carries
 * it there as the Window asked (ADR 0116, ADR 0125), on arc.ts's arc, 40
 * ms away a round trip. The Person
 * works on this machine, in a repository with a commit never pushed and
 * changes not committed; "Move to Project" on the Thread's card lists
 * arc's Project under arc, and it opens "Move Thread", which says what
 * goes and what stays, and takes a message for the Agent there. The Thread then
 * is arc's: its card, its Pane, its Agent, which goes on with the
 * message; and arc's folder is as this machine's was, on the same branch
 * and commit with the same changes not committed. A folder on arc with
 * changes of its own takes the Thread into a Copy, and stays as it was. A
 * Project of this machine takes the Thread at once, from the same
 * dialog. A Thread at work waits for its turn's end, as its own line
 * over the composer says, with Cancel; arc expects this machine
 * meanwhile, as its Settings → Devices say; and "Stop and move now"
 * stops the turn and moves it. With BANDA_E2E_SHOTS set to a folder, it leaves pictures of
 * what it checks.
 */
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { type Arc, newArc, put, SHOTS, shot, withArc } from "./arc"
import {
  git,
  lineOf,
  openTask,
  sidebarOf,
  toastsOf,
  toSection,
  type Window,
} from "./window"

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  window = arc = stopArc = undefined
})

/** The Thread the Person moves, started on this machine. */
const TITLE = "Release feed for the engine"

/** A Project's Threads, each its title and how its latest turn stands,
 * as the engine `banda` reaches lists them. */
function threadsOf(banda: (...args: string[]) => string, project: string) {
  const { ok } = JSON.parse(
    banda("call", "agents.tasks", "--project", project)
  ) as { ok: { tasks: { title: string; latest?: { state: string } }[] } }
  return ok.tasks.map(({ title, latest }) => [title, latest?.state])
}

/**
 * The same repository on both machines, as far as `main`: "banda" here,
 * where the work went on, on `feat/feed` with a commit never pushed, a
 * file changed and a new one; and "banda" on arc, clean. This machine
 * has "notes" too, a folder with no git. A Thread done in this machine's
 * "banda", open in the window, which reaches arc.
 */
async function onBoth() {
  arc = newArc({ latency: 40 })
  stopArc = await arc.start()
  const here = join(arc.code.here, "banda")
  const there = join(arc.code.arc, "banda")
  put(here, { "feed.txt": "one\n", "README.md": "banda\n" })
  git(here, "init", "-q", "-b", "main")
  git(here, "config", "user.name", "Roma")
  git(here, "config", "user.email", "roma@banda.so")
  git(here, "add", "-A")
  git(here, "commit", "-qm", "First")
  git(arc.code.here, "clone", "-q", here, arc.disk(there))
  // The work that went on here since.
  git(here, "switch", "-qc", "feat/feed")
  put(here, { "feed.txt": "one\ntwo\n" })
  git(here, "commit", "-qam", "Never pushed")
  put(here, { "feed.txt": "one\ntwo\nthree\n", "notes.txt": "new\n" })
  const theirs = JSON.parse(arc.banda("project", "add", there)).ok.id as string
  window = await withArc(arc)
  const { page } = window
  const ours = JSON.parse(window.banda("project", "add", here)).ok.id as string
  const notes = join(arc.code.here, "notes")
  put(notes, { "today.md": "notes\n" })
  const beside = JSON.parse(window.banda("project", "add", notes)).ok
    .id as string
  window.banda(
    "call",
    "agents.send",
    "--project",
    ours,
    "--params",
    JSON.stringify({ harness: "fake", text: TITLE, settings: null })
  )
  await expect
    .poll(() => threadsOf(window!.banda, ours))
    .toEqual([[TITLE, "done"]])
  const thread = await openTask(page, TITLE)
  await expect(thread.getByText(`You said: ${TITLE}`)).toBeVisible()
  return {
    page,
    thread,
    here,
    there: arc.disk(there),
    ours,
    theirs,
    beside,
  }
}

type Pane = {
  id: string
  project: string
  kind: string
  args: {
    selected?: string | null
    thread?: string | null
    terminal?: string | null
  }
}

/** The Panes this machine's window shows, as its engine keeps them for
 * it: the window's own arrangement, a tab's at a door. */
async function panesOf() {
  const { workspaces } = (await window!.asWindow("workspaces.list")) as {
    workspaces: { columns: { panes: Pane[] }[] }[]
  }
  return workspaces
    .flatMap((one) => one.columns.flatMap((column) => column.panes))
    .filter((pane) => pane.kind !== "agents.task" || pane.args.thread)
}

/** The card's "Move to Project", open: this machine's other Projects,
 * then arc's under arc. */
async function movesOf(page: Page) {
  await sidebarOf(page)
    .getByRole("option", { name: new RegExp(`^${TITLE}`) })
    .click({ button: "right" })
  const menu = page.getByRole("menu", { name: "Task menu" })
  await menu.getByRole("menuitem", { name: "Move to Project" }).click()
  const moves = page.getByRole("menu").last()
  // Each with its sign before its name.
  await expect(moves.getByRole("menuitem")).toHaveText([/notes$/, /banda$/])
  // arc's Project is under arc's name.
  await expect(moves.getByRole("group")).toContainText("arc")
  return moves
}

/** "Move Thread", opened for arc's Project from the Thread's card. */
async function moveToArc(page: Page) {
  const moves = await movesOf(page)
  // The pointer stays in the submenu, which closes as it leaves.
  const box = (await moves.boundingBox())!
  await shot(page, "move-0-card-menu", {
    at: { x: box.x + box.width / 2, y: box.y + box.height / 2 },
  })
  await moves.getByRole("menuitem", { name: /banda$/ }).click()
  const dialog = page.getByRole("dialog", { name: "Move Task" })
  await expect(dialog).toBeVisible()
  // It opens with arc's Project picked.
  await expect(
    dialog.getByRole("option", { name: "banda, arc" })
  ).toHaveAttribute("aria-selected", "true")
  return dialog
}

test("a Thread moves to arc's Project with its folder's work, its Agent goes on there with the message, and arc's folder is as this one was", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, here, there, ours, theirs } = await onBoth()
  const was = git(here, "status", "--porcelain")
  const head = git(here, "rev-parse", "HEAD")
  // Files beside the Thread, in its Group, on a folder of this machine.
  const [lead] = await panesOf()
  const files = { dir: here, open: [], selected: "feed.txt" }
  const place = { to: "group", pane: lead!.id }
  await window!.asWindow("workspaces.open", {
    project: ours,
    kind: "files.tree",
    args: files,
    place,
  })
  await expect
    .poll(async () => (await panesOf()).map((pane) => pane.kind))
    .toEqual(["agents.task", "files.tree"])
  const [, beside] = await panesOf()
  // And a shell, which waits for what is typed: its header says where
  // it is once the engine said what runs in it.
  const shell = { terminal: null, title: "Terminal", shell: true, done: null }
  const opened = {
    project: ours,
    kind: "terminal.terminal",
    args: shell,
    place,
  }
  await window!.asWindow("workspaces.open", opened)
  await expect
    .poll(async () =>
      (await panesOf()).find((pane) => pane.kind === "terminal.terminal")
    )
    .toMatchObject({ args: { terminal: expect.any(String) } })
  const idle = (await panesOf()).find(
    (pane) => pane.kind === "terminal.terminal"
  )!
  await expect(
    page.locator(`section[data-tile="${idle.id}"] header`)
  ).toContainText("banda")
  const typed = (terminal: string) => {
    const write = JSON.stringify({ terminal, data: "" })
    try {
      window!.banda(
        "call",
        "terminal.write",
        "--project",
        ours,
        "--params",
        write
      )
      return "runs"
    } catch {
      return "gone"
    }
  }
  expect(typed(idle.args.terminal!)).toBe("runs")

  const dialog = await moveToArc(page)
  // It lists this machine's other Project first, then arc's under arc,
  // and not the one the Thread is in.
  const places = dialog.getByRole("option")
  await expect(places).toHaveCount(2)
  await expect(places.nth(0)).toHaveAccessibleName(/^notes, /)
  await expect(places.nth(1)).toHaveAccessibleName("banda, arc")
  await expect(dialog.getByRole("listbox")).toContainText("arc")
  const move = dialog.getByRole("button", { name: /^Move/ })
  // What goes, as both folders say it: the branch and its work.
  await expect(dialog).toContainText(
    "The whole conversation, with its images and Visuals."
  )
  await expect(dialog).toContainText("feat/feed")
  await expect(dialog).toContainText("with 2 files not committed.")
  await expect(dialog).toContainText(/Ignored files stay on \S+\./)
  await expect(move).toHaveText("Move")
  await shot(page, "move-1-dialog")

  // A message for the Agent there: the work goes on, on arc.
  const message = dialog.getByRole("textbox")
  await expect(message).toHaveAttribute(
    "placeholder",
    "Write to Fake AI on arc, to go on there…"
  )
  await message.fill("go on there")
  await expect(move).toHaveText("Move and send")
  await shot(page, "move-2-message")
  await move.click()
  await expect(dialog).toBeHidden()
  await expect(toastsOf(page)).toContainText("Moved to banda on arc")
  await shot(page, "move-3-moved", { toasts: true })

  // It is arc's now: there whole, and here no more.
  await expect.poll(() => threadsOf(window!.banda, ours)).toEqual([])
  await expect
    .poll(() => threadsOf(arc!.banda, theirs).map(([title]) => title))
    .toEqual([TITLE])
  await expect(lineOf(page, TITLE)).toBeVisible()
  // Its card shows it on arc, with the line of its move, and its Agent
  // went on with the message, handed the Thread's history.
  const thread = page.getByRole("region", { name: TITLE, exact: true })
  // What it said here came along, and its Agent on arc reads it too.
  await expect(
    thread.getByText(`You said: ${TITLE}`, { exact: true }).first()
  ).toBeVisible()
  // The Panes went along, each the one it was (ADR 0150, decision 6):
  // the Thread's, and Files, on arc's folder from its top, with no row
  // of this machine's picked.
  await expect
    .poll(async () =>
      (await panesOf()).map(({ id, project, args }) => [
        id,
        project,
        args.selected ?? null,
      ])
    )
    .toEqual([
      [lead!.id, theirs, null],
      [beside!.id, theirs, null],
      [idle.id, theirs, null],
    ])
  // The shell that waited is a fresh one there, and the one it was
  // stopped where it ran.
  await expect
    .poll(
      async () =>
        (await panesOf()).find((pane) => pane.id === idle.id)?.args.terminal
    )
    .not.toBe(idle.args.terminal)
  await expect.poll(() => typed(idle.args.terminal!)).toBe("gone")
  await expect(
    page
      .getByRole("region", { name: "banda", exact: true })
      .getByRole("treeitem", { name: /^notes\.txt/ })
  ).toBeVisible()
  await expect(thread).toContainText(/Moved here from “banda” on \S+\./)
  await expect(thread).toContainText("came with it")
  await expect(thread).toContainText("go on there")
  await expect
    .poll(() => threadsOf(arc!.banda, theirs))
    .toEqual([[TITLE, "done"]])

  // arc's folder is as this one was: the branch, the commit never
  // pushed, and the changes not committed; this one is not touched.
  expect(git(there, "symbolic-ref", "--short", "HEAD").trim()).toBe("feat/feed")
  expect(git(there, "rev-parse", "HEAD")).toBe(head)
  expect(git(there, "status", "--porcelain")).toBe(was)
  for (const name of ["feed.txt", "notes.txt"])
    expect(readFileSync(join(there, name), "utf8"), name).toBe(
      readFileSync(join(here, name), "utf8")
    )
  expect(git(here, "status", "--porcelain")).toBe(was)
  await shot(page, "move-4-on-arc")
})

test("the open side chat moves with the Task to arc, keeps its own history and drafts there (#5026)", async () => {
  test.setTimeout(180_000)
  const { page, thread, ours, theirs } = await onBoth()
  const main = thread.getByRole("textbox", { name: /Message to Fake AI/ })
  await main.fill("remember apples")
  await main.press("Enter")
  await expect(thread.getByText("I will remember apples.")).toBeVisible()
  await page.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Side chat" }).click()
  const side = page.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: /Message to Fake AI/ })
  await box.fill("remember pears")
  await box.press("Enter")
  await expect(side.getByText("I will remember pears.")).toBeVisible()
  const tabs = async () =>
    (await panesOf()).map(({ id, project, args }) => [id, project, args.thread])
  const before = await tabs()
  expect(before).toHaveLength(2)

  const dialog = await moveToArc(page)
  await dialog.getByRole("button", { name: "Move", exact: true }).click()
  await expect(toastsOf(page)).toContainText("Moved to banda on arc")
  await expect.poll(() => threadsOf(window!.banda, ours)).toEqual([])
  await expect
    .poll(() => threadsOf(arc!.banda, theirs))
    .toEqual([[TITLE, "done"]])
  await expect
    .poll(tabs)
    .toEqual(before.map(([id, , thread]) => [id, theirs, thread]))

  // Fake AI keeps its sessions on the first machine. The two prompts
  // on arc show exactly which history reached each Agent there.
  await expect(side).toContainText("Moved here from")
  await box.fill("what did you read")
  await box.press("Enter")
  await expect(side).toContainText("[Person] remember apples")
  await expect(side).toContainText("[Side chat] [Person] remember pears")
  await main.fill("what did you read")
  await main.press("Enter")
  await expect(thread).toContainText("[Person] remember apples")
  await expect(thread).not.toContainText("pears")
  await side.getByRole("button", { name: "Put in my message" }).click()
  await expect(main).toContainText(
    "Keep both layouts until the migration is complete."
  )
  await shot(page, "move-side-chat")
})

test("a folder on arc with changes of its own takes the Thread into a Copy, and is not touched (ADR 0150)", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, here, there, ours, theirs } = await onBoth()
  put(there, { "feed.txt": "arc's own\n" })

  const dialog = await moveToArc(page)
  await expect(dialog).toContainText("with 2 files not committed.")
  await expect(dialog).toContainText(
    /banda on arc has changes of its own, so the Task works in a Copy there\. Ignored files stay on \S+\./
  )
  await shot(page, "move-5-into-a-copy")
  await dialog.getByRole("button", { name: "Move", exact: true }).click()
  await expect(toastsOf(page)).toContainText("Moved to banda on arc")
  await expect.poll(() => threadsOf(window!.banda, ours)).toEqual([])
  expect(threadsOf(arc!.banda, theirs).map(([title]) => title)).toEqual([TITLE])

  // arc's folder is as it was, and the work is in a Copy of it, as this
  // machine's folder has it.
  expect(readFileSync(join(there, "feed.txt"), "utf8")).toBe("arc's own\n")
  const { ok } = JSON.parse(
    arc!.banda(
      "call",
      "projects.copies",
      "--params",
      JSON.stringify({ project: theirs })
    )
  ) as { ok: { folder: string }[] | { copies: { folder: string }[] } }
  const [copy] = Array.isArray(ok) ? ok : ok.copies
  // Read as files: its git is arc's, by arc's own paths.
  const landed = arc!.disk(copy!.folder)
  for (const name of ["feed.txt", "notes.txt"])
    expect(readFileSync(join(landed, name), "utf8"), name).toBe(
      readFileSync(join(here, name), "utf8")
    )
  // The Thread's line says where it works.
  const thread = page.getByRole("region", { name: TITLE, exact: true })
  await expect(thread).toContainText("a Copy of this Project's folder")
})

test("Move to Project… in the Pane's Thread menu opens Move Thread, and a Project of this machine takes the Thread with the keys alone", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, thread: pane, here, ours, beside } = await onBoth()
  const was = git(here, "status", "--porcelain")

  // A click on the title of the focused Pane opens the Thread menu.
  await pane
    .locator("header")
    .getByRole("button", { name: TITLE, exact: true })
    .click()
  await page.getByRole("menuitem", { name: /Move to Project…/ }).click()
  const dialog = page.getByRole("dialog", { name: "Move Task" })
  await expect(dialog).toBeVisible()
  // The first Project has the focus: Enter picks it, and Enter again
  // moves the Thread there.
  const notes = dialog.getByRole("option", { name: /^notes, / })
  await expect(notes).toBeFocused()
  await page.keyboard.press("Enter")
  await expect(notes).toHaveAttribute("aria-selected", "true")
  await expect(dialog).toContainText(
    "Fake AI works in notes from now on. What it changed here stays in this folder."
  )
  // No message box: its Agent is the same, on the same machine.
  await expect(dialog.getByRole("textbox")).toHaveCount(0)
  await shot(page, "move-6-beside")
  await page.keyboard.press("Enter")
  await expect(dialog).toBeHidden()
  await expect(toastsOf(page)).toContainText("Moved to notes")

  await expect.poll(() => threadsOf(window!.banda, ours)).toEqual([])
  expect(threadsOf(window!.banda, beside)).toEqual([[TITLE, "done"]])
  // Its Pane shows it in notes, and the folder it left is as it was.
  const thread = page.getByRole("region", { name: TITLE, exact: true })
  await expect(thread).toContainText("Moved here from “banda”.")
  expect(git(here, "status", "--porcelain")).toBe(was)

  // A window that was closed as it moved still has its Pane in the
  // Project it left: as it opens, that Project says where it went, and
  // the Pane follows (ADR 0150, decision 7).
  const panes = await panesOf()
  const id = panes[0]!.args.thread
  expect(panes.map((pane) => pane.project)).toEqual([beside])
  const back = { thread: id, from: beside, to: ours, panes: [], projects: [] }
  await window!.asWindow("workspaces.follow", back)
  await expect
    .poll(async () => (await panesOf()).map((pane) => pane.project))
    .toEqual([ours])
  await page.reload()
  await expect
    .poll(async () => (await panesOf()).map((pane) => pane.project))
    .toEqual([beside])
  await expect(thread).toContainText("Moved here from “banda”.")
})

test("a Thread at work waits to move, its line over the composer cancels it, arc's Settings say whom it expects, and Stop and move now moves it", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, thread, ours, theirs } = await onBoth()
  const { ok } = JSON.parse(
    window!.banda("call", "agents.tasks", "--project", ours)
  ) as { ok: { tasks: { id: string }[] } }
  // Its Agent works on until it is stopped.
  window!.banda(
    "call",
    "agents.send",
    "--project",
    ours,
    "--params",
    JSON.stringify({ thread: ok.tasks[0]!.id, text: "wait" })
  )
  await expect
    .poll(() => threadsOf(window!.banda, ours))
    .toEqual([[TITLE, "running"]])

  let dialog = await moveToArc(page)
  await expect(dialog).toContainText(
    "It is at work. It moves when its turn ends, and you can close Banda meanwhile."
  )
  await expect(
    dialog.getByRole("button", { name: "Stop and move now" })
  ).toBeEnabled()
  await shot(page, "move-7-at-work")
  await dialog.getByRole("button", { name: "Move", exact: true }).click()
  await expect(dialog).toBeHidden()

  // Its engine waits, and the Thread says so, in every window.
  const line = thread.getByRole("group", { name: "Move", exact: true })
  await expect(line).toContainText("Moves to banda on arc when its turn ends")
  await expect(line.getByRole("button", { name: "Move now" })).toBeVisible()
  await shot(page, "move-8-waits")

  // arc expects this machine for it, into that Project.
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Devices")
  await settings
    .getByRole("radiogroup", { name: "Settings for" })
    .getByRole("radio", { name: "arc" })
    .click()
  const guest = settings.locator("[data-guest]")
  await expect(guest).toContainText("Into banda · until ")
  await shot(page, "move-9-expected")
  await page.keyboard.press("Escape")

  // Cancelled, it stays, at work as it was.
  await line.getByRole("button", { name: "Cancel" }).click()
  await expect(line).toBeHidden()
  await expect(toastsOf(page)).toContainText(
    "Not moved: the Task stays in banda."
  )
  expect(threadsOf(window!.banda, ours)).toEqual([[TITLE, "running"]])
  expect(threadsOf(arc!.banda, theirs)).toEqual([])

  // Asked again with its turn stopped, it moves now.
  dialog = await moveToArc(page)
  await dialog.getByRole("button", { name: "Stop and move now" }).click()
  await expect(toastsOf(page)).toContainText("Moved to banda on arc")
  await expect.poll(() => threadsOf(window!.banda, ours)).toEqual([])
  await expect
    .poll(() => threadsOf(arc!.banda, theirs).map(([title]) => title))
    .toEqual([TITLE])
  // arc expects it no more.
  await expect
    .poll(
      () =>
        (
          JSON.parse(arc!.banda("call", "network.list")) as {
            ok: { guests: unknown[] }
          }
        ).ok.guests
    )
    .toEqual([])
})
