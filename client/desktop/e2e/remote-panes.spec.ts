/**
 * Another machine's Panes run on its engine, and this device only draws
 * them (ADR 0106), slice by slice, on arc.ts's arc, 40 ms away a round
 * trip. Step 1a: a new tile on arc's Project offers what opens there and
 * shows the rest dimmed, "Not on arc yet" (decision 2); an act goes where
 * its values live, by one router, from a key, a menu or a Pane alike, and
 * one arc does not run says so in a toast, never a click that does
 * nothing (law 3). Step 1a″: a Pane goes to its Project's machine by the
 * directory this device keeps, never by a host its arrangement keeps, so
 * one restored while arc is away says so, and none goes to this machine
 * in arc's place (decision 1). The same-path job runs this spec with arc
 * in a mount namespace of its own (ci.yml's `same-path`): the `new-pane`
 * and `restore` roads, and step 5a's `start-account`: a new Thread on arc
 * starts on arc's account. With BANDA_E2E_SHOTS set to a folder, it leaves
 * pictures of what it checks.
 */
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import { type Arc, newArc, put, SHOTS, shot, withArc } from "./arc"
import { codexEntry } from "./limits"
import {
  agentAnswers,
  agentCalls,
  atDoor,
  bandaMenu,
  headerShows,
  newTile,
  nextCard,
  offered,
  openTask,
  pictures,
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

/** The title of arc's Thread in its Project "banda". */
const TITLE = "Bench remote Panes"

/** arc's Threads in `project`, each its title and whether it is archived,
 * as arc's engine lists them. */
function archivedOn(on: Pick<Arc, "banda">, project: string) {
  const { ok } = JSON.parse(
    on.banda("call", "agents.tasks", "--project", project)
  ) as { ok: { tasks: { title: string; archived?: object }[] } }
  return ok.tasks.map(({ title, archived }) => [title, archived !== undefined])
}

/**
 * arc's Project "banda", with a Thread done for each of `titles`, open in
 * the window from its line: the first. arc's engine runs apart from the
 * window's ssh, so a link that goes leaves it working.
 * `before` readies arc's files before its engine starts.
 */
async function onArc(titles = [TITLE], before?: (arc: Arc) => void) {
  arc = newArc({ latency: 40 })
  before?.(arc)
  stopArc = await arc.start()
  const folder = join(arc.code.arc, "banda")
  put(arc.disk(folder), { "README.md": "arc\n" })
  const project = JSON.parse(arc.banda("project", "add", folder)).ok
    .id as string
  for (const title of titles) {
    arc.send(project, title)
    await expect
      .poll(() => arc!.states(project).find(([one]) => one === title)?.[1])
      .toBe("done")
  }
  window = await withArc(arc)
  const { page } = window
  const thread = await openTask(page, titles[0]!)
  await expect(thread.getByText(`You said: ${titles[0]}`)).toBeVisible()
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  return { page, thread, composer, project }
}

test("+ beside an Agent on arc, in the new window, opens what opens on arc and dims the rest, not on arc yet; while arc is away nothing is picked (#3968)", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page } = await onArc()
  const card = nextCard(page)
  const item = (name: string) =>
    page.getByRole("menuitem", { name: new RegExp(`^${name}`) })
  const plus = async (name: string) => {
    await expect(async () => {
      if (!(await item(name).isVisible()))
        await card
          .getByRole("button", { name: "Open beside the Agent" })
          .click({ timeout: 2000 })
      await expect(item(name)).toBeVisible({ timeout: 2000 })
    }).toPass()
    return item(name)
  }
  const browser = await plus("Browser")
  await expect(browser).toBeDisabled()
  await expect(browser).toContainText("Not on arc yet")
  await expect(item("Terminal")).toBeEnabled()
  await shot(page, "next-plus-arc")
  await item("Files").click()
  await expect(
    card.locator("[data-tabs='0'] [data-carries]").getByRole("tab")
  ).toHaveCount(1)

  arc!.blackhole(true)
  await expect(
    card.getByRole("status").filter({ hasText: "arc is away" }).first()
  ).toBeVisible({ timeout: 60_000 })
  await expect(await plus("Terminal")).toBeDisabled()
})

test("a new tile on arc's Project offers what opens on arc and dims the rest, not on arc yet; while arc is away nothing is picked", async () => {
  // A silent link is ended in about 15 s, as its hold's pings go
  // unanswered, and comes back after its waits.
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, composer } = await onArc()
  await composer.focus()
  // The new tile is a new Task on arc.
  const launcher = await newTile(page)
  await expect(
    launcher.getByRole("textbox", { name: "Message to Fake AI" })
  ).toHaveAttribute("aria-placeholder", /^Write to Fake AI on arc\./)
  // What opens on arc is live; the rest stays in view, dimmed, with why.
  const button = (name: string) => offered(launcher, name)
  for (const name of ["Terminal", "Files"])
    await expect(button(name), name).toBeEnabled()
  for (const name of ["Browser"])
    await expect(button(name), name).toBeDisabled()
  await expect(
    launcher.getByText("Not on arc yet", { exact: true })
  ).toBeVisible()
  await shot(page, "new-pane-arc")
  // Its start stands once arc said the Agent it starts on is ready: past
  // its first second unanswered, what sets an Agent up stands in its
  // place, "or open" with it (ADR 0140, decision 6), and stays while arc
  // is away and cannot answer (#5094).
  await page.waitForTimeout(1_500)
  await expect(
    launcher.getByRole("region", { name: "Connect an Agent" })
  ).toHaveCount(0, { timeout: 60_000 })

  // arc away: the Frame's pill says so, and nothing is picked.
  arc!.blackhole(true)
  const away = launcher.getByRole("status").filter({ hasText: "arc is away" })
  await expect(away).toBeVisible({ timeout: 60_000 })
  await expect(button("Terminal")).toBeDisabled()
  await shot(page, "new-pane-arc-away")

  // Back, a terminal picked there takes the tile's place, on arc.
  arc!.blackhole(false)
  await expect(away).toHaveCount(0, { timeout: 90_000 })
  await button("Terminal").click()
  await expect(page.getByRole("group", { name: "Or open" })).toHaveCount(0)
  await expect(
    page.getByRole("region", { name: "Terminal screen" })
  ).toHaveAttribute("data-state", "running")
})

test("an act arc does not run says so from the Banda menu and by its key alike, on arc's Project, and nothing opens", async () => {
  const { page, composer } = await onArc()
  const toasts = page
    .getByRole("region", { name: "Notifications" })
    .getByRole("listitem")
  const tiles = page.locator("section[data-tile]")
  const shown = await tiles.count()
  // The Banda menu's page, in arc's Project: arc's Panes open no browser
  // yet.
  await composer.focus()
  await bandaMenu(page)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  await menu.getByRole("combobox", { name: "Search" }).fill("example.com")
  await menu.getByRole("option", { name: "Open example.com" }).click()
  await expect(
    toasts.filter({ hasText: "Not on arc yet: Open in a browser" })
  ).toBeVisible()
  await shot(page, "not-on-arc-toast", { toasts: true })
  // Alt+Shift+Enter, which opens a browser here, the same.
  await composer.focus()
  await page.keyboard.press("Alt+Shift+Enter")
  await expect(
    toasts.filter({ hasText: "Not on arc yet: New browser" })
  ).toBeVisible()
  await expect(tiles).toHaveCount(shown)
})

test("arc's Thread is archived on arc's engine from a key and from its Pane's menu alike, never on this machine's", async () => {
  const second = "Second on arc"
  const { page, composer, project } = await onArc([TITLE, second])
  // Alt+S, from its Message box.
  await composer.focus()
  await page.keyboard.press("Alt+S")
  await expect(
    page.getByRole("region", { name: TITLE, exact: true })
  ).toBeHidden()
  await expect
    .poll(() => archivedOn(arc!, project))
    .toEqual(
      expect.arrayContaining([
        [TITLE, true],
        [second, false],
      ])
    )
  // The other, from its header's menu.
  const other = await openTask(page, second)
  await expect(other.getByText(`You said: ${second}`)).toBeVisible()
  await other
    .locator("header")
    .getByRole("button", { name: second, exact: true })
    .click()
  await page.getByRole("menuitem", { name: /Archive thread/ }).click()
  await expect(other).toBeHidden()
  await expect
    .poll(() => archivedOn(arc!, project))
    .toEqual(
      expect.arrayContaining([
        [TITLE, true],
        [second, true],
      ])
    )
  // This machine's engine was sent none of it.
  await expect(
    page
      .getByRole("region", { name: "Notifications" })
      .getByText("There is no such Task.")
  ).toHaveCount(0)
})

/** The window quit and started again on what it left, its storage too,
 * a start that went well, as the test says (ADR 0039); arc is left as it
 * is, so one held now is never reached in the new window's life. */
async function again(): Promise<Page> {
  const { dir, page } = window!
  await page.evaluate(() => localStorage.removeItem("banda.starts"))
  await window!.app.close()
  window = await withArc(arc!, { dir })
  return window.page
}

test("arc's Thread restored as the window starts again with arc away from the first moment says arc is away, by the directory alone: the arrangement names no machine", async () => {
  test.skip(atDoor(), "it starts the desktop's window again; a tab reloads")
  // A silent link is ended in about 15 s, as its hold's pings go
  // unanswered, and comes back after its waits.
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  await onArc()
  // The engine keeps the window's arrangement with no host in a Pane's
  // args: which machine has the Project is this device's to keep.
  expect(window!.banda("call", "workspaces.list")).not.toContain('"host"')

  // arc in a black hole as the window starts again on what it left: it is
  // never reached in this window's life.
  arc!.blackhole(true)
  const page = await again()
  const thread = page.getByRole("region", { name: TITLE, exact: true })
  const pill = thread.locator("[data-machine-pill] [role=status]")
  await expect(pill).toHaveText("arc is away", { timeout: 60_000 })
  // Its header and its Message box name arc, and what is sent waits for
  // arc, by the host's name as the directory keeps it (ADR 0105).
  await expect(thread.locator("header").first()).toContainText("arc")
  await expect(
    thread.getByRole("textbox", { name: /^Message to / })
  ).toHaveAttribute(
    "aria-placeholder",
    "arc is away. Yours goes when it is back."
  )
  await expect(
    thread.getByRole("button", { name: "Send when back" })
  ).toHaveAttribute("data-tip", /^Sends once arc is back, until /)
  // Never this machine's in arc's place, nor a Project no machine has.
  await expect(
    page.getByText("This window does not reach that machine")
  ).toHaveCount(0)
  await expect(page.getByText("There is no such Task.")).toHaveCount(0)
  await shot(page, "restored-away")

  // Back, the same Pane shows arc's Thread.
  arc!.blackhole(false)
  await expect(pill).toHaveCount(0, { timeout: 90_000 })
  await expect(thread.getByText(`You said: ${TITLE}`)).toBeVisible()
})

test("what waits for arc still shows after a restart with arc held from the first moment, by the directory and the row this device kept, and goes to arc once it is back (H5e-2)", async () => {
  test.skip(atDoor(), "it starts the desktop's window again; a tab reloads")
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  await onArc()
  expect(window!.banda("call", "workspaces.list")).not.toContain('"host"')
  arc!.blackhole(true)
  const held = window!.page.getByRole("region", { name: TITLE, exact: true })
  await expect(held.locator("[data-machine-pill] [role=status]")).toHaveText(
    "arc is away",
    { timeout: 60_000 }
  )
  const words = "and run them again with 8 shards"
  const box = held.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill(words)
  await box.press("Enter")
  await expect(
    held.getByRole("list", { name: "Waiting for arc" })
  ).toContainText(words)

  // Started again with arc held: its Pane knows arc from the directory
  // this device keeps, and its Thread's row as the device kept it, as of
  // when it last heard arc (#1243).
  const page = await again()
  const thread = page.getByRole("region", { name: TITLE, exact: true })
  const waits = thread.getByRole("list", { name: "Waiting for arc" })
  await expect(waits.getByRole("listitem")).toHaveCount(1)
  await expect(waits).toContainText(words)
  const pill = thread.locator("[data-machine-pill]")
  await expect(pill).toHaveText("arc is away · 1 waiting", { timeout: 60_000 })
  // "banda · arc · its title" in its header, with its Mark and how it
  // stood as last heard.
  expect(await headerShows(thread)).toEqual([
    "mark",
    "project",
    "machine",
    TITLE,
    expect.stringMatching(/^Open /),
    "buttons",
  ])
  await expect(
    thread.locator("header").first().getByRole("img", { name: "banda" })
  ).toBeVisible()
  await expect(thread.locator("header").first()).toContainText("arc")
  await expect(
    thread.getByRole("textbox", { name: "Message to Fake AI" })
  ).toHaveAttribute(
    "aria-placeholder",
    "arc is away. Yours goes when it is back."
  )
  await shot(page, "restored-away-waiting")

  // Back, it goes to arc, once.
  arc!.blackhole(false)
  await expect(pill).toHaveCount(0, { timeout: 90_000 })
  await expect(waits).toHaveCount(0, { timeout: 30_000 })
  const answered = thread.getByText("The tests passed.")
  await expect(answered).toHaveCount(1, { timeout: 30_000 })
  await expect(thread.getByText(words, { exact: true })).toHaveCount(1)
})

/** arc's account a new Thread starts on, in its `agents.toml`. */
const startsOnArc = (on: Arc, account: string) =>
  put(join(on.dir, "config"), {
    "agents.toml": `[start]\naccount = "${account}"\n`,
  })

test("a new Thread on arc starts on arc's account, by arc's agents.toml, in a Project and in No Project, and follows that file while it waits", async () => {
  // arc has an account this machine does not, and starts on it; this
  // machine's agents.toml names none, so its own first would be Fake AI.
  const { page, composer, project } = await onArc([TITLE], (on) => {
    const list = join(on.dir, "config/harnesses.toml")
    const fake = readFileSync(list, "utf8")
    const work = fake
      .replace('id = "fake"', 'id = "work"')
      .replace('name = "Fake AI"', 'name = "Work"')
    writeFileSync(list, `${fake}\n${work}`)
    startsOnArc(on, "work")
  })
  await composer.focus()
  await newTile(page)
  const draft = page
    .getByRole("region", { name: "New Task" })
    .and(page.locator('[data-focused="true"]'))
  const message = (to: string) =>
    draft.getByRole("textbox", { name: `Message to ${to}` })
  await expect(message("Work")).toHaveAttribute(
    "aria-placeholder",
    /^Write to Work on arc\./
  )
  await shot(page, "new-thread-arc-account")

  // A Pane opened on arc reads arc's list of Harnesses again, once the
  // last read is 2 s old. Through that, and in a draft that has only just
  // opened, every frame names the account and shows the mode.
  await expect(draft.getByRole("button", { name: /^Mode: / })).toBeVisible()
  const blinks = await draft.evaluateHandle((region) => {
    const seen: string[] = []
    new MutationObserver(() => {
      if (document.querySelector('[aria-label="Message to the Agent"]'))
        seen.push("no account")
      if (!region.querySelector('[aria-label^="Mode: "]')) seen.push("no mode")
    }).observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["aria-label"],
    })
    return seen
  })
  await page.waitForTimeout(2_200)
  await message("Work").focus()
  await newTile(page)
  await expect(message("Work")).toBeVisible()
  // The new draft names its account at once, before arc has answered that
  // read: a blink would come a few round trips later.
  await page.waitForTimeout(1_000)
  expect(await blinks.jsonValue()).toEqual([])

  // arc's file changes, and the draft follows, as Settings on arc would.
  startsOnArc(arc!, "fake")
  await expect(message("Fake AI")).toBeVisible()
  startsOnArc(arc!, "work")
  await expect(message("Work")).toBeVisible()

  // Moved to this machine it starts on this machine's own: a Harness of
  // one machine may not be on another, so moving there leaves it to choose.
  const menu = () => page.getByRole("menu")
  const onArcMenu = () =>
    menu().getByRole("group", { name: "arc", exact: true })
  await draft.getByRole("button", { name: "Project: banda on arc" }).click()
  await menu()
    .getByRole("menuitemradio", { name: /^No Project/ })
    .first()
    .click()
  await expect(message("Fake AI")).toBeVisible()

  // In arc's No Project it has no Project to ask, and starts by arc's
  // file all the same, and follows it.
  await draft.getByRole("button", { name: "Project: No Project" }).click()
  await onArcMenu()
    .getByRole("menuitemradio", { name: /^No Project/ })
    .click()
  await expect(
    draft.getByRole("button", { name: "Project: No Project on arc" })
  ).toBeVisible()
  await expect(message("Work")).toBeVisible()
  // The draft reads arc's file as it moves there. That read done, the
  // next change comes only as arc tells it: one read by the draft itself,
  // and undone within the 120 ms arc's engine takes as one change
  // (`QUIET`), is no change to arc, which then tells nothing.
  await page.waitForTimeout(1_000)
  startsOnArc(arc!, "fake")
  await expect(message("Fake AI")).toBeVisible()
  startsOnArc(arc!, "work")
  await expect(message("Work")).toBeVisible()
  await draft
    .getByRole("button", { name: "Project: No Project on arc" })
    .click()
  await onArcMenu()
    .getByRole("menuitemradio", { name: /^banda/ })
    .click()
  await expect(message("Work")).toBeVisible()

  // It starts there, on arc's engine.
  await message("Work").fill("Started on Work")
  await message("Work").press("Enter")
  await expect(
    page
      .getByRole("region", { name: "Started on Work", exact: true })
      .getByText("You said: Started on Work")
  ).toBeVisible()
  const { ok } = JSON.parse(
    arc!.banda("call", "agents.tasks", "--project", project)
  ) as { ok: { tasks: { title: string; harness: string }[] } }
  expect(ok.tasks.find((one) => one.title === "Started on Work")?.harness).toBe(
    "work"
  )
})

test("what arc's Agent opens shows beside its Thread in this window, marked and out of focus, and a browser, which no Agent opens, opens nothing (ADR 0120, decision 6)", async () => {
  const { page, thread, composer } = await onArc()
  // A turn from this window, so the Agent's session is its Thread's.
  await composer.fill("go on")
  await composer.press("Enter")
  await expect(thread.getByText("You said: go on")).toBeVisible()
  const tiles = page.locator("section[data-tile]")
  const before = await tiles.count()

  // A browser is no Pane an Agent opens: arc refuses it, and nothing
  // opens here.
  const browser = await agentCalls(arc!, "open_pane", {
    kind: "browser.browser",
    args: { url: "https://example.invalid/" },
  })
  expect(browser.isError).toBe(true)
  // The Diff the Agent opens on arc: arc placed it in its own
  // arrangement, with a window or none, and said that it asked. Asked
  // until this window, which follows arc from when it shows the Thread,
  // has heard it: one shown already opens nothing twice.
  const diff = page.locator('section[data-tile][data-marked="true"]')
  await expect(async () => {
    const { pane } = await agentAnswers(arc!, "open_pane", {
      kind: "git.diff",
      args: { scope: { kind: "changes" } },
    })
    expect(pane).toBeTruthy()
    await expect(diff).toHaveCount(1, { timeout: 2_000 })
  }).toPass()

  // This window heard it, and its own engine placed it: beside the Task
  // on its card, as a tab, marked as an Agent's, and the Task keeps the
  // focus. It is arc's Diff, on arc's engine.
  await expect(tiles).toHaveCount(before + 1)
  await expect(diff.locator("header").first()).toContainText("arc")
  const tabs = nextCard(page).locator("[data-tabs] [data-carries]")
  await expect(tabs).toHaveCount(1)
  await expect(diff).not.toHaveAttribute("data-focused", "true")
  await shot(page, "arc-agent-opens-a-diff")

  // Asked again, it is shown already: nothing opens twice.
  await agentAnswers(arc!, "open_pane", {
    kind: "git.diff",
    args: { scope: { kind: "changes" } },
  })
  const { pane: file } = await agentAnswers(arc!, "open_pane", {
    kind: "files.file",
    args: { path: "README.md" },
  })
  expect(file).toBeTruthy()
  // The file's tab is there beside the Diff's.
  await expect(tabs).toHaveCount(2)
})

const sharedAccount = { id: "codex-shared", name: "Shared" }

function arcWithLimits({ dir }: Arc) {
  const list = join(dir, "config/harnesses.toml")
  writeFileSync(
    list,
    readFileSync(list, "utf8") + codexEntry(dir, "arc@example.com", 85)
  )
}

async function openUsage(page: Page, composer: Locator) {
  await composer.focus()
  const menu = await bandaMenu(page)
  await menu.getByRole("combobox", { name: "Search" }).fill("Usage")
  await menu.getByRole("option", { name: "Usage", exact: true }).click()
  const usage = page.locator("[data-sheet]")
  await expect(usage).toHaveAttribute("aria-label", "Usage")
  return usage
}

test("Usage opened from arc defaults to all machines, can pick either and marks a partial view when arc goes away (ADR 0213)", async () => {
  test.setTimeout(180_000)
  // arc has a Codex account with limits; this machine has none.
  const { page, composer } = await onArc([TITLE], arcWithLimits)
  arc!.banda("call", "harnesses.limits", "--params", '{"read":true}')
  const usage = await openUsage(page, composer)

  // Even from arc's Thread the first view includes both machines.
  const whose = usage.getByRole("radiogroup", { name: "Usage for" })
  const arcs = whose.getByRole("radio", { name: "arc" })
  const all = whose.getByRole("radio", { name: "All machines" })
  await expect(all).toHaveAttribute("aria-checked", "true")
  await expect(usage.getByRole("tab", { name: "Limits" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
  const weekly = usage.getByRole("meter", { name: "Weekly used" })
  await expect(weekly).toHaveAttribute("aria-valuenow", "85")
  await arcs.click()
  await expect(arcs).toHaveAttribute("aria-checked", "true")
  await expect(weekly).toHaveAttribute("aria-valuenow", "85")
  await shot(page, "usage-for-arc")

  // This machine's own: no account here has limits. The pick stays as
  // the tab changes.
  await arcs.press("ArrowLeft")
  const here = whose.getByRole("radio", { name: /^This / })
  await expect(here).toHaveAttribute("aria-checked", "true")
  await expect(
    usage
      .getByRole("region", { name: "Fake AI" })
      .getByText("Limits unavailable")
  ).toBeVisible()
  await expect(weekly).toHaveCount(0)
  await expect(here).toBeFocused()
  await usage.getByRole("tab", { name: "Cost" }).click()
  await expect(here).toHaveAttribute("aria-checked", "true")
  await usage.getByRole("tab", { name: "Limits" }).click()
  await arcs.click()
  await expect(weekly).toHaveAttribute("aria-valuenow", "85")

  // A period we have seen is still available after trying one we
  // have not seen while the machine is away.
  await usage.getByRole("tab", { name: "Tokens" }).click()
  const empty = usage.getByText(/^No (requests counted|local journals)/)
  await expect(empty).toBeVisible()
  arc!.blackhole(true)
  await expect(
    usage.locator("[data-machine-pill=arc]").getByText("arc is away")
  ).toBeVisible({ timeout: 60_000 })
  await usage.getByRole("radio", { name: "30d" }).click()
  await expect(usage.getByText(/^No reading for this view/)).toBeVisible()
  await usage.getByRole("radio", { name: "7d" }).click()
  await expect(empty).toBeVisible()
  await usage.getByRole("tab", { name: "Limits" }).click()
  await expect(weekly).toHaveAttribute("aria-valuenow", "85")
  await shot(page, "usage-for-arc-away")
  await all.click()
  await expect(usage.getByText("Partial · arc is away")).toBeVisible()
  await expect(weekly).toHaveCount(0)
  await shot(page, "usage-all-away")
  await arcs.click()
  await expect(weekly).toHaveAttribute("aria-valuenow", "85")
  await all.click()
  arc!.blackhole(false)
  await expect(weekly).toHaveAttribute("aria-valuenow", "85", {
    timeout: 60_000,
  })
  await expect(usage.getByText("Partial · arc is away")).toHaveCount(0)

  if (!atDoor()) {
    // Removing the last ssh host drops the switch. The remaining
    // machine still hears a newly added account.
    await arcs.click()
    writeFileSync(join(window!.dir, "config/hosts.toml"), "")
    await expect(whose).toHaveCount(0)
    await expect(weekly).toHaveCount(0)
    const file = join(window!.dir, "config/harnesses.toml")
    writeFileSync(
      file,
      readFileSync(file, "utf8") +
        codexEntry(window!.dir, "local@example.com", 35)
    )
    window!.banda("call", "harnesses.limits", "--params", '{"read":true}')
    await expect(weekly).toHaveAttribute("aria-valuenow", "35")
  }
})

test("Usage shares a journal filter between Tokens and Cost, never with the same account IDs on another machine", async () => {
  test.setTimeout(180_000)
  function twoAccounts({ dir }: { dir: string }) {
    const list = join(dir, "config/harnesses.toml")
    writeFileSync(
      list,
      readFileSync(list, "utf8") +
        codexEntry(dir, "one@example.com", 10) +
        codexEntry(dir, "two@example.com", 20, sharedAccount)
    )
  }
  const { page, composer } = await onArc([TITLE], twoAccounts)
  twoAccounts(window!)
  const usage = await openUsage(page, composer)
  const whose = usage.getByRole("radiogroup", { name: "Usage for" })
  await whose.getByRole("radio", { name: "arc" }).click()
  await usage.getByRole("tab", { name: "Tokens" }).click()
  const week = usage.getByRole("radio", { name: "7d" })
  await expect(week).toHaveAttribute("aria-checked", "true")
  const shared = usage.getByRole("button", { name: "Shared", exact: true })
  await shared.click()
  await usage.getByRole("tab", { name: "Cost" }).click()
  await expect(shared).toHaveAttribute("aria-pressed", "false")

  await whose.getByRole("radio", { name: /^This / }).click()
  await expect(shared).toHaveAttribute("aria-pressed", "true")
})

test("Usage counts a copied journal once and both continuations, with the same totals in the bar (ADR 0213)", async () => {
  test.setTimeout(180_000)
  const timestamp = new Date(Date.now() - 5 * 60_000).toISOString()
  function answer(id: string, scale: number) {
    return {
      type: "token_usage_record",
      timestamp,
      payload: {
        response_id: id,
        usage: {
          input_tokens: 100 * scale,
          cached_input_tokens: 60 * scale,
          cache_write_input_tokens: 15 * scale,
          output_tokens: 10 * scale,
        },
      },
    }
  }
  function journal(dir: string, id: string, scale: number) {
    const list = join(dir, "config/harnesses.toml")
    writeFileSync(
      list,
      readFileSync(list, "utf8") + codexEntry(dir, "same@example.com", 40)
    )
    const records = [
      { type: "session_meta", timestamp, payload: { id: "copied" } },
      { type: "turn_context", timestamp, payload: { model: "gpt-6.3-astra" } },
      { type: "event_msg", timestamp, payload: { type: "task_started" } },
      answer("common", 500),
      answer(id, scale),
    ]
    put(join(dir, "home-codex", "sessions"), {
      "test.jsonl": records.map((x) => JSON.stringify(x)).join("\n") + "\n",
    })
  }
  const { page, composer } = await onArc([TITLE], ({ dir }) =>
    journal(dir, "there", 1000)
  )
  journal(window!.dir, "here", 500)
  for (const machine of [window!, arc!])
    machine.banda("call", "harnesses.limits", "--params", '{"read":true}')

  // Keep the page behind the engines even after advancing its clock.
  await page.clock.install({ time: Date.now() - 3 * 60_000 })
  const usage = await openUsage(page, composer)
  await expect(usage.getByText("2 machines", { exact: true })).toBeVisible()
  await expect(usage.getByRole("meter", { name: "Weekly used" })).toHaveCount(1)
  await shot(page, "usage-all-limits")
  const tokens = usage.getByRole("tab", { name: "Tokens" })
  await tokens.click()
  const total = usage.locator(".text-figure")
  // 110k here + 165k there, with 55k in common.
  await expect(total).toHaveText("220k")
  await expect(
    usage.getByText("1 repeated request counted once.")
  ).toBeVisible()
  await usage.getByRole("radio", { name: "24h" }).click()
  await expect(usage.getByTitle(/^Codex · arc: /)).toBeAttached()
  await expect(usage.getByTitle(/^Codex · This .*: /)).toBeAttached()
  await usage.getByRole("radio", { name: "7d" }).click()
  await expect(total).toHaveText("220k")
  // Returning to the same selection shows the current minute's total
  // immediately, even while the next read waits for arc.
  const whose = usage.getByRole("radiogroup", { name: "Usage for" })
  await whose.getByRole("radio", { name: /^This / }).click()
  await expect(total).toHaveText("110k")
  arc!.blackhole(true)
  try {
    await expect.poll(() => arc!.applies()?.hole).toBe(true)
    await whose.getByRole("radio", { name: "All machines" }).click()
    await expect(total).toHaveText("220k", { timeout: 5_000 })
  } finally {
    arc!.blackhole(false)
  }
  await shot(page, "usage-all-tokens")
  if (SHOTS) await pictures(window!, "usage-all-tokens", [1440, 728, 390])
  if (!atDoor()) {
    // When the Window's own engine is silent, arc still has its 165k.
    const pid = window!.engine()!
    process.kill(pid, "SIGSTOP")
    try {
      await expect(usage.getByText(/^Partial · This .* is away/)).toBeVisible({
        timeout: 60_000,
      })
      await expect(total).toHaveText("165k")
    } finally {
      process.kill(pid, "SIGCONT")
    }
    await expect(total).toHaveText("220k", { timeout: 30_000 })
  }
  await usage.getByRole("tab", { name: "Cost" }).click()
  await expect(total).toHaveText("$1.55")
  await shot(page, "usage-all-cost")
  const local = usage.getByRole("button", { name: /Codex This / })
  await local.click()
  await expect(total).toHaveText("$1.16")
  await tokens.click()
  await expect(total).toHaveText("165k")
  await local.click()
  await expect(total).toHaveText("220k")
  await whose.getByRole("radio", { name: "arc" }).click()
  await expect(total).toHaveText("165k")

  // The same folder can change ownership while the Person looks at
  // one machine. Never filter the old total with the new Account IDs.
  await whose.getByRole("radio", { name: /^This / }).click()
  await expect(total).toHaveText("110k")
  const file = join(window!.dir, "config/harnesses.toml")
  writeFileSync(
    file,
    readFileSync(file, "utf8").replace(
      'id = "codex"',
      'id = "local-work"\nname = "Local work"\nof = "codex"'
    )
  )
  await expect(usage.getByText(/^Local work/).first()).toBeVisible()
  await expect(total).toHaveText("110k")
  arc!.blackhole(true)
  try {
    await expect.poll(() => arc!.applies()?.hole).toBe(true)
    await whose.getByRole("radio", { name: "All machines" }).click()
    await expect(usage.getByText("Counting usage…")).toBeVisible({
      timeout: 5_000,
    })
    await expect(total).toHaveCount(0)
  } finally {
    arc!.blackhole(false)
  }
  await expect(total).toHaveText("220k")
  await expect(
    usage.getByRole("button", { name: /Local work This / })
  ).toBeVisible()

  // The same machines stay selected on Limits, but after a minute
  // the old count no longer belongs on screen while the next one loads.
  await usage.getByRole("tab", { name: "Limits" }).click()
  await page.clock.fastForward("02:00")
  arc!.blackhole(true)
  try {
    await expect.poll(() => arc!.applies()?.hole).toBe(true)
    await tokens.click()
    await expect(usage.getByText("Counting usage…")).toBeVisible({
      timeout: 5_000,
    })
    await expect(total).toHaveCount(0)
  } finally {
    arc!.blackhole(false)
  }
  await expect(total).toHaveText("220k")
  await page.keyboard.press("Escape")
  await page.getByRole("button", { name: /^Usage limits:/ }).click()
  await expect(page.getByText(/Last 24h · 220k tokens · \$1\.55/)).toBeVisible()
})

test("the bar's Limits count arc's accounts too: listed under arc, dim as of when arc is away, and an account on both machines once (ADR 0120, decision 5)", async () => {
  test.setTimeout(180_000)
  // arc has a Codex account, 85% of its week spent; this machine none.
  const { page } = await onArc([TITLE], arcWithLimits)
  arc!.banda("call", "harnesses.limits", "--params", '{"read":true}')
  const widget = page.getByRole("button", { name: /^Usage limits:/ })
  await expect(widget).toHaveAttribute("title", "Codex: Weekly 85%")
  await widget.click()
  const popup = page.getByRole("dialog", { name: "Usage limits" })
  const arcs = popup.getByRole("region", { name: "arc", exact: true })
  await expect(
    arcs.getByRole("meter", { name: "Weekly used" })
  ).toHaveAttribute("aria-valuenow", "85")
  await page.keyboard.press("Escape")

  // Another account here, with more room: the bar says the best of the
  // Harness over both machines, this machine's listed first.
  const mine = join(window!.dir, "config/harnesses.toml")
  const before = readFileSync(mine, "utf8")
  const local = codexEntry(window!.dir, "mac@example.com", 40)
  writeFileSync(mine, before + local)
  window!.banda("call", "harnesses.limits", "--params", '{"read":true}')
  await expect(widget).toHaveAttribute(
    "title",
    "Codex: Weekly 40% · Weekly 85%"
  )
  await widget.click()
  const meters = popup.getByRole("meter", { name: "Weekly used" })
  await expect(meters).toHaveCount(2)
  await expect(meters.first()).toHaveAttribute("aria-valuenow", "40")
  await expect(popup.getByText("most room")).toHaveCount(1)
  await shot(page, "limits-with-arc")

  // arc away: what it said stands, dim, as of when it was last heard.
  arc!.blackhole(true)
  await expect(arcs.getByText(/^as of /)).toBeVisible({ timeout: 60_000 })
  await expect(
    arcs.getByRole("meter", { name: "Weekly used" })
  ).toHaveAttribute("aria-valuenow", "85")
  await shot(page, "limits-with-arc-away")
  await page.keyboard.press("Escape")

  // The account arc has, signed in here too: one account, counted once,
  // with this machine.
  writeFileSync(
    mine,
    before +
      local +
      codexEntry(window!.dir, "arc@example.com", 85, sharedAccount)
  )
  window!.banda("call", "harnesses.limits", "--params", '{"read":true}')
  await expect(widget).toHaveAttribute(
    "title",
    "Codex: Weekly 40% · Shared Weekly 85%"
  )
  await widget.click()
  await expect(meters).toHaveCount(2)
  await expect(arcs).toHaveCount(0)
})
