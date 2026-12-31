import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  answersLate,
  toSection,
  bandaMenu,
  cardTask,
  draftTask,
  lineOf,
  nextCard,
  pictures,
  startWindow,
  terminalIn,
  textOf,
  type Window,
} from "./window"

let window: Window

/** The settings Pane in `page`. */
const settingsIn = (page: Page): Locator =>
  page.getByRole("region", { name: "Settings", exact: true })

/** Alt+, in `page`, and the settings Pane it opens. */
async function openSettings(page: Page): Promise<Locator> {
  await page.keyboard.press("Alt+Comma")
  const settings = settingsIn(page)
  await expect(settings).toBeVisible()
  return settings
}

/** Goes to a row its section does not draw, as the search finds it (ADR
 * 0149, decision 2). */
async function find(settings: Locator, key: string) {
  await settings.getByRole("textbox", { name: "Search settings" }).fill(key)
  await settings
    .getByRole("button", { name: new RegExp(`· ${key.replace(".", "\\.")}$`) })
    .click()
  await expect(settings.locator(`[data-key="${key}"]`)).toBeVisible()
}

test.afterEach(async () => {
  await window?.close()
})

test("Alt+, opens the settings Pane, which writes the files and follows them (ADR 0016)", async () => {
  window = await startWindow({
    look: "# Mine.\n[gaps]\ninner = 6\n",
  })
  const { app, page, dir } = window
  const file = join(dir, "config/look.toml")
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()

  const settings = await openSettings(page)
  await expect(settings.getByRole("heading", { name: "General" })).toBeVisible()
  await toSection(settings, "Appearance")

  // With no other machine, no line says where the file is or whose copy
  // it is: they are this machine's (ADR 0149, decision 6); with another,
  // remote-settings.spec says they show.
  await expect(settings.locator("[data-whose]")).toHaveCount(0)

  // Each value says where it comes from; the Person's has a ↶. A key the
  // section does not draw is found by the search (ADR 0149).
  await expect(settings.locator('[data-key="gaps.inner"]')).toHaveCount(0)
  await expect(settings.locator("[data-settings-more]")).toContainText(
    "more keys live in look.toml"
  )
  await find(settings, "gaps.inner")
  const inner = settings.locator('[data-key="gaps.inner"]')
  await expect(inner.getByRole("button", { name: /^Reset / })).toHaveAttribute(
    "data-tip",
    /look\.toml:3$/
  )
  await expect(inner.getByRole("spinbutton", { name: "Inner" })).toHaveValue(
    "6"
  )

  // A change applies at once, and keeps the file's comment.
  await find(settings, "tile.border")
  const border = settings.locator('[data-key="tile.border"]')
  const field = border.getByRole("spinbutton", { name: "Border" })
  await field.fill("3")
  await field.press("Enter")
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toBe("# Mine.\n[gaps]\ninner = 6\n\n[tile]\nborder = 3\n")
  await expect(page.locator("html")).toHaveCSS("--tile-border", "3px")
  await expect(border.getByRole("button", { name: /^Reset / })).toHaveAttribute(
    "data-tip",
    /look\.toml:6$/
  )
  await page.screenshot({ path: "test-results/settings-appearance.png" })

  // A value the file would not take is refused, said at the row.
  await field.fill("-1")
  await field.press("Enter")
  await expect(border.getByRole("alert")).toBeVisible()
  expect(readFileSync(file, "utf8")).toContain("border = 3")

  // ↶ takes the line out, and Banda's own shows again. The field's blur
  // on the way sends -1 once more; only ↶'s answer counts, so the refusal
  // goes with the value it was against.
  await border.getByRole("button", { name: "Reset tile.border" }).click()
  await expect.poll(() => readFileSync(file, "utf8")).not.toContain("border")
  await expect(border.getByRole("alert")).toHaveCount(0)

  // A hand edit shows as soon as it is saved.
  await find(settings, "gaps.inner")
  writeFileSync(file, "[gaps]\ninner = 9\n")
  await expect(inner.getByRole("spinbutton", { name: "Inner" })).toHaveValue(
    "9"
  )

  // A value that does not read shows at its key's row, though the row's
  // value is still Banda's own.
  await find(settings, "tile.border")
  writeFileSync(file, '[gaps]\ninner = 9\n\n[tile]\nborder = "thick"\n')
  await expect(border.getByRole("alert")).toContainText("thick")
  writeFileSync(file, "[gaps]\ninner = 9\n")
  await expect(border.getByRole("alert")).toHaveCount(0)

  // The search finds a row in any section, and goes to it.
  await page.keyboard.press("/")
  await page.keyboard.type("volume")
  await settings.getByRole("button", { name: /Volume/ }).click()
  await expect(
    settings.getByRole("heading", { name: "Notifications" })
  ).toBeVisible()

  // One Sheet, in the window: the sidebar's gear goes to it, where it is,
  // and its × takes it away.
  await page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("button", { name: "Settings" })
    .click()
  await expect(settings).toHaveCount(1)
  await expect(
    settings.getByRole("heading", { name: "Notifications" })
  ).toBeVisible()
  expect(app.windows()).toHaveLength(1)
  await settings.getByRole("button", { name: "Close Settings" }).click()
  await expect(settings).toHaveCount(0)
})

test("Appearance: a theme's card, the mode, the glass, the corners and the accent each write their key of look.toml (ADR 0100, decision 6)", async () => {
  window = await startWindow({ look: "# Mine.\n" })
  const { page, dir } = window
  const file = join(dir, "config/look.toml")
  const said = () => readFileSync(file, "utf8")
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const settings = await openSettings(page)
  await toSection(settings, "Appearance")

  // The themes are cards, this device's first and in force, each with a
  // picture of its two schemes; a card pressed writes `theme`.
  const themes = settings.getByRole("radiogroup", { name: "Theme" })
  const device = themes.getByRole("radio", { name: /This device's/ })
  await expect(device).toBeChecked()
  await expect(device.locator("[data-scheme]")).toHaveCount(2)
  const mac = themes.getByRole("radio", { name: /Banda macOS/ })
  await expect(mac.locator("[data-scheme]")).toHaveCount(2)
  await mac.click()
  await expect.poll(said).toContain('theme = "macos"')
  await expect(mac).toBeChecked()
  await expect(device).not.toBeChecked()

  // The mode, side by side.
  const mode = settings.getByRole("radiogroup", { name: "Mode" })
  await expect(mode.getByRole("radio", { name: "System" })).toBeChecked()
  await mode.getByRole("radio", { name: "Dark" }).click()
  await expect.poll(said).toContain('mode = "dark"')
  await expect(page.locator("html")).toHaveClass(/dark/)
  await expect(mode.getByRole("radio", { name: "Dark" })).toBeChecked()

  // The glass, a switch.
  const glass = settings.getByRole("switch", { name: "Glass" })
  await expect(glass).toBeChecked()
  await glass.click()
  await expect.poll(said).toContain("[desk]\nglass = false")
  await expect(glass).not.toBeChecked()

  // The corners: the theme's own until one is picked, and again as the
  // key goes.
  const corners = settings.getByRole("radiogroup", { name: "Corners" })
  const own = corners.getByRole("radio", { name: "Theme's" })
  await expect(own).toBeChecked()
  await corners.getByRole("radio", { name: "Square" }).click()
  await expect.poll(said).toContain("[shape]\nroundness = 0")
  await expect(page.locator("html")).toHaveCSS("--tile-radius", "0px")
  await expect(corners.getByRole("radio", { name: "Square" })).toBeChecked()
  await own.click()
  await expect.poll(said).not.toContain("roundness")
  await expect(own).toBeChecked()

  // The accent: a colour of the theme's palette, by its name.
  const accent = settings.getByRole("radiogroup", { name: "Accent" })
  await expect(accent.getByRole("radio")).toHaveCount(8)
  await accent.getByRole("radio", { name: "Red" }).click()
  await expect.poll(said).toContain('[colors]\naccent = "red"')
  await expect(accent.getByRole("radio", { name: "Red" })).toBeChecked()
  await accent.getByRole("radio", { name: "Theme's" }).click()
  await expect.poll(said).not.toContain("accent")

  // Each is drawn once: the schema's rows for them are gone, and the old
  // radius with them; the rest of the file's keys are no rows (ADR 0149).
  for (const key of ["theme", "mode", "desk.glass", "shape.roundness"])
    await expect(settings.locator(`[data-key="${key}"]`)).toHaveCount(1)
  await expect(settings.locator('[data-key="radius"]')).toHaveCount(0)
  await expect(settings.locator('[data-key="colors"]')).toHaveCount(0)
  await expect(settings.locator('[data-key="tile.border"]')).toHaveCount(0)
  expect(said()).toContain("# Mine.")

  // The foot says what else the file holds, and asks an Agent for it: a
  // new Task, which takes the Sheet away (ADR 0149, decision 3).
  const more = settings.locator("[data-settings-more]")
  await expect(more).toContainText("more keys live in look.toml")
  await more.getByRole("button", { name: "Ask an Agent" }).click()
  await expect(settings).toHaveCount(0)
  await expect(
    page.getByText("I want to change Banda's settings in look.toml.").first()
  ).toBeVisible()
})

test("Agents show each account as a card, its page who is signed in, and write harnesses.toml", async () => {
  window = await startWindow({ account: true, oldCli: true })
  const { page, dir } = window
  const file = join(dir, "config/harnesses.toml")
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  // Full access written into agents.toml by hand is no one's choice: where
  // the fence does not hold, as here, it counts only as the Person picks
  // it in Settings, which writes through the engine (ADR 0083).
  const agents = join(dir, "config/agents.toml")
  writeFileSync(agents, '[start.fake]\nmode = "full_access"\n')
  const settings = await openSettings(page)
  await toSection(settings, "Agents")
  const next = settings.getByRole("group", { name: "New Tasks" })
  await expect(next.getByRole("status")).toContainText(
    "New Tasks start on Fake AI"
  )
  await expect(
    settings.locator('[data-key="start.account"], [data-key="harness"]').first()
  ).toHaveAttribute("data-key", "start.account")
  // The keys the section leaves to the file are agents.toml's, and its
  // card names each file that holds them; harnesses.toml's limits, which
  // no card draws, are its too, and the search finds them (ADR 0149).
  await expect(settings.locator('[data-key="enter"]')).toBeVisible()
  await expect(settings.locator('[data-key="seen-after"]')).toHaveCount(0)
  await expect(settings.locator("[data-settings-more]")).toContainText(
    "more keys live in harnesses.toml and agents.toml"
  )
  await find(settings, "limits.warn")
  await expect(settings.locator('[data-key="limits.warn"]')).toBeInViewport()

  // Each account is a card, by Harness (ADR 0093, decision 9); the card
  // opens its page, which takes the card's name.
  const fake = settings.getByRole("group", { name: "Fake AI" })
  await expect(fake.getByText("Not signed in")).toBeVisible()
  await expect(fake.getByText("Default")).toBeVisible()
  await settings.getByRole("button", { name: "Open Fake AI" }).click()
  await expect(fake.getByText("Limits unavailable")).toBeVisible()
  await expect(
    settings.getByRole("button", { name: "Accounts", exact: true })
  ).toBeVisible()
  await expect(
    fake.getByText(/^fake-cli 1\.0\.0 · banda-fake-agent \d/)
  ).toBeVisible()
  await expect(
    fake
      .getByRole("status")
      .filter({ hasText: /1\.0\.0 is older than 2\.0\.0/ })
  ).toBeVisible()
  await expect(fake.getByText("Not signed in.")).toBeVisible()

  await fake.getByRole("button", { name: "Sign in with Fake browser" }).click()
  await expect(fake.getByText("person@example.invalid")).toBeVisible()
  await expect(fake.getByText("Fake Pro")).toBeVisible()
  await settings.screenshot({ path: "test-results/settings-agents.png" })

  await fake.getByRole("button", { name: "Sign out" }).click()
  const asking = page.getByRole("dialog", { name: "Sign out of Fake AI?" })
  await asking.getByRole("button", { name: "Sign out" }).click()
  await expect(fake.getByText("Not signed in.")).toBeVisible()

  // A way that runs in a terminal opens one over the settings, in a
  // dialog (`SectionProps.open`): a code there signs in.
  await fake.getByRole("button", { name: "Sign in with Fake account" }).click()
  const over = page.getByRole("dialog", { name: "Sign in: Fake account" })
  const screen = over.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("fake-code")
  await page.keyboard.press("Enter")
  await expect(fake.getByText("person@example.invalid")).toBeVisible()
  await expect(over).toBeHidden()
  await fake.getByRole("button", { name: "Sign out" }).click()
  await asking.getByRole("button", { name: "Sign out" }).click()
  await expect(fake.getByText("Not signed in.")).toBeVisible()

  // What a new Thread starts with is agents.toml's, set from the
  // Message box's own mode and "how", and ↶ gives it back to the Harness. The file's
  // Full access shows as Supervised until the Person picks it here.
  await fake.getByRole("button", { name: "Mode: Supervised" }).click()
  await page.getByRole("menuitemradio", { name: /Full access/ }).click()
  await expect
    .poll(() => textOf(agents))
    .toContain('[start.fake]\nmode = "full_access"')
  await expect(
    fake.getByRole("button", { name: "Mode: Full access" })
  ).toBeVisible()
  await fake.getByRole("button", { name: "Fake AI's own" }).click()
  await expect.poll(() => textOf(agents)).not.toContain("[start.fake]")
  expect(readFileSync(file, "utf8")).not.toContain("[harness.start]")

  // Off, the entry stays in the file, and no new Thread starts on it.
  await fake.getByRole("switch", { name: "Fake AI on" }).click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toContain("enabled = false")
  await expect(fake.getByText("Off: no new Task starts on it.")).toBeVisible()
  await fake.getByRole("switch", { name: "Fake AI on" }).click()
  await expect.poll(() => readFileSync(file, "utf8")).not.toContain("enabled")

  // Its name and emblem are its entry's in harnesses.toml (ADR 0093).
  await fake.getByRole("button", { name: "Experiments" }).click()
  await expect.poll(() => textOf(file)).toContain('icon = "experiments"')
  await fake
    .getByRole("group", { name: "Colour" })
    .getByRole("button", { name: "Rose" })
    .click()
  await expect.poll(() => textOf(file)).toContain("colour = 2")
  // The first account on is the default till another is made it.
  await expect(fake.getByRole("button", { name: "Default" })).toBeDisabled()
  await fake.getByRole("textbox", { name: "Account name" }).fill("Fake Work")
  await fake.getByRole("textbox", { name: "Account name" }).press("Enter")
  await expect.poll(() => textOf(file)).toContain('name = "Fake Work"')
  const work = settings.getByRole("group", { name: "Fake Work" })
  await work.getByRole("button", { name: "Accounts", exact: true }).click()
  await expect(work.getByText("Default")).toBeVisible()
  await work.getByRole("button", { name: "Open Fake Work" }).click()
  await work.getByRole("textbox", { name: "Account name" }).fill("Fake AI")
  await work.getByRole("textbox", { name: "Account name" }).press("Enter")
  await expect.poll(() => textOf(file)).toContain('name = "Fake AI"')
  await fake.getByRole("button", { name: "Accounts", exact: true }).click()

  // A new entry, and taking it out.
  await settings.getByRole("button", { name: /Add an Agent/ }).click()
  const adding = page.getByRole("dialog", { name: "Add an Agent" })
  await adding.getByLabel("Name").fill("Other Agent")
  await expect(adding.getByLabel("ID")).toHaveValue("other-agent")
  await adding.getByLabel("Command").fill("other-acp --stdio 'a b'")
  await adding.getByRole("button", { name: "Add" }).click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toContain(
      '[[harness]]\nid = "other-agent"\nname = "Other Agent"\ncommand = "other-acp"\nargs = ["--stdio", "a b"]\n'
    )
  const other = settings.getByRole("group", { name: "Other Agent" })
  await settings.getByRole("button", { name: "Open Other Agent" }).click()
  await expect(
    other.getByRole("textbox", { name: "Other Agent command" })
  ).toHaveValue("other-acp --stdio 'a b'")
  await other.getByRole("button", { name: "Remove" }).click()
  await page
    .getByRole("dialog", { name: "Remove Other Agent?" })
    .getByRole("button", { name: "Remove" })
    .click()
  await expect(other).toHaveCount(0)
  // Removal hides the Account but keeps the source needed by old sessions.
  const removed = readFileSync(file, "utf8")
  expect(removed).toContain('id = "other-agent"')
  expect(removed).toContain("[harness.retired]")
  expect(removed).toContain('to = "fake"')

  // A mistake made in an editor shows here, at its line, and the list
  // from before stays.
  const good = readFileSync(file, "utf8")
  writeFileSync(file, `${good}\n[[harness]]\nid = "nobody"\n`)
  const lines = good.split("\n").length + 1
  await expect(settings.getByRole("alert")).toContainText(
    `harnesses.toml:${lines}:1: Banda does not know a Harness "nobody"`
  )
  await expect(fake).toBeVisible()
  writeFileSync(file, good)
  await expect(settings.getByRole("alert")).toHaveCount(0)

  // What Enter does while an Agent works is agents.toml's, under the
  // Harnesses.
  const enter = settings.locator('[data-key="enter"]')
  await expect(enter).toContainText(/while the Agent works/)
  await enter.getByRole("radio", { name: "queue" }).click()
  await expect
    .poll(() => textOf(join(dir, "config/agents.toml")))
    .toMatch(/^enter = "queue"$/m)
  await expect(enter.getByRole("radio", { name: "queue" })).toHaveAttribute(
    "aria-checked",
    "true"
  )
})

test("General, the sidebar's card lines, and hearing a sound", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const settings = await openSettings(page)
  await toSection(settings, "General")
  await expect(settings.getByText(/^banda \d/)).toBeVisible()
  // These settings say how they come and go.
  await expect(
    settings.getByText(
      /^Comes in over the tiles, from the Banda menu or with .+; Esc, a click on the tiles or its × takes it away\.$/
    )
  ).toBeVisible()
  // The fence, off in the tests: why, what Full access means then, and
  // where each Harness's new Threads' mode is (ADR 0083).
  const fence = settings.locator('[data-key="fence"]')
  await expect(fence).toContainText(
    "Off. It is off until it is designed whole (BANDA_FENCE=on turns it on). New Tasks start Auto, unless you set another mode for them."
  )
  await expect(fence).toContainText(
    "In Full access, an Agent is you, in Banda too."
  )
  await fence.getByRole("button", { name: "New Tasks' mode" }).click()
  await expect(settings.getByRole("group", { name: "Fake AI" })).toBeVisible()

  await toSection(settings, "Sidebar")
  // Layout and origin grouping are separate settings.
  await expect(settings.locator('[data-key="preset"]')).toHaveCount(0)
  await expect(settings.locator('[data-key="group"]')).toBeVisible()
  const origin = settings
    .locator('[data-key="projects.origin"]')
    .getByRole("switch")
  await expect(origin).toBeChecked()
  await origin.click()
  await expect
    .poll(() => textOf(join(dir, "config/sidebar.toml")))
    .toMatch(/^origin = false$/m)
  // Each key says what it does.
  await expect(settings.locator('[data-key="card"]')).toContainText(
    "How many lines a card has in the sidebar. A change also applies to the small inbox."
  )
  // Two lines by default.
  const card = settings.getByRole("radiogroup", { name: "Card lines" })
  await expect(card.getByRole("radio")).toHaveText(["1", "2"])
  const one = card.getByRole("radio", { name: "1" })
  const two = card.getByRole("radio", { name: "2" })
  await expect(two).toHaveAttribute("aria-checked", "true")
  const saved = () => textOf(join(dir, "config/sidebar.toml"))
  await one.click()
  await expect(one).toHaveAttribute("aria-checked", "true")
  await expect.poll(saved).toMatch(/^card = 1$/m)
  await two.click()
  await expect(two).toHaveAttribute("aria-checked", "true")
  await expect.poll(saved).toMatch(/^card = 2$/m)

  await toSection(settings, "Notifications")
  await settings.getByRole("button", { name: "Play the sounds" }).click()
  // A number between two is a slider, and a step of it one write.
  await settings.getByRole("slider", { name: "Volume" }).press("ArrowRight")
  await expect
    .poll(() => textOf(join(dir, "config/look.toml")))
    .toMatch(/^volume = 0\.61$/m)
  await find(settings, "sound.done")
  await settings.getByRole("button", { name: "Play done" }).click()
  await expect(settings.locator('[data-key="notify.done"]')).toContainText(
    "finished"
  )
  await expect(
    settings.locator('[data-key="notify.done"]').getByRole("switch")
  ).toHaveAttribute("aria-checked", "true")
})

test("a search brings every key a section draws itself into view, lit (#2431)", async () => {
  window = await startWindow()
  const { page } = window
  await cardTask(window)
  const settings = await openSettings(page)
  const schema = join(
    import.meta.dirname,
    "../../../sdk/contract/src/generated/schema/machine.schema.json"
  )
  const machine = JSON.parse(readFileSync(schema, "utf8")) as {
    properties: object
  }
  const keys = [
    // All of the file, so a key it gains is held too.
    ...Object.keys(machine.properties),
    "harness",
    "start.account",
    "start.fallback",
    "agents.sites",
    "theme",
    "colors.accent",
  ]
  for (const key of keys) {
    await find(settings, key)
    const lit = settings.locator("[data-lit]")
    await expect(lit, key).toHaveCount(1)
    await expect(lit).toHaveAttribute("data-key", key)
    await expect(lit).toBeInViewport()
  }
})

test("Settings files lists every settings file and whether it reads, apart from the Files App's section (ADR 0016)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const settings = await openSettings(page)
  const sections = settings.getByRole("navigation", {
    name: "Settings sections",
  })
  await toSection(settings, "Settings files")
  await expect(
    settings.getByRole("heading", { name: "Settings files" })
  ).toBeVisible()
  // look.toml's row: the innermost block with its name and an Open.
  const look = settings
    .getByRole("main")
    .locator("div")
    .filter({ has: page.getByText("look.toml", { exact: true }) })
    .filter({ has: page.getByRole("button", { name: "Open", exact: true }) })
    .last()
  await expect(look.getByRole("button", { name: "Open" })).toBeVisible()
  await page.screenshot({ path: "test-results/settings-files.png" })

  // A file that does not read says its first problem in its row.
  writeFileSync(join(dir, "config/look.toml"), 'radius = "round"\n')
  await expect(look).toContainText("look.toml:1")

  // The Files App's section keeps its own name and file.
  await toSection(settings, "Files")
  await expect(
    settings.getByRole("heading", { name: "Files", exact: true })
  ).toBeVisible()
  await expect(
    sections.getByRole("button", { name: /^Files/ })
  ).toHaveAttribute("aria-current", "page")
})

test("Keys: the lines of keys.toml, a key changed and taken out, and the reset chord (ADR 0005, decision 11)", async () => {
  window = await startWindow({
    files: {
      "config/keys.toml":
        '[binds]\n# mine\n"Alt+J" = "pane.close"\n"Alt+W" = "none"\n',
    },
  })
  const { page, dir } = window
  const file = join(dir, "config/keys.toml")
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const settings = await openSettings(page)
  await toSection(settings, "Keys")

  // Each line: its key, what it runs, and where it is.
  const close = settings.locator('[data-key="Alt+J"]')
  await expect(close).toContainText("pane.close")
  await expect(close.getByRole("button", { name: /^Reset / })).toHaveAttribute(
    "data-tip",
    /keys\.toml:3$/
  )
  await expect(settings.locator('[data-key="Alt+W"]')).toContainText(
    "goes to the Pane"
  )

  // The next key pressed is the line's; one that would be typed is not.
  await close.getByRole("button", { name: "Change Alt+J" }).click()
  await page.keyboard.press("KeyQ")
  await expect(close.getByRole("alert")).toContainText("would be typed")
  await close.getByRole("button", { name: "Change Alt+J" }).click()
  await page.keyboard.press("Alt+KeyQ")
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toBe('[binds]\n# mine\n"Alt+Q" = "pane.close"\n"Alt+W" = "none"\n')
  // It stays on its line, its comment above it.
  await expect(
    settings
      .locator('[data-key="Alt+Q"]')
      .getByRole("button", { name: /^Reset / })
  ).toHaveAttribute("data-tip", /keys\.toml:3$/)

  // The reset chord brings the window's own keys back, and goes to Keys:
  // Alt+Q is nothing again, and Alt+W closes the Pane. Esc takes the
  // Sheet away, and the focus goes back where it was (ADR 0102, decision
  // 5).
  await page.keyboard.press("Escape")
  await expect(settings).toHaveCount(0)
  await composer.click()
  await page.keyboard.press("Control+Alt+Shift+KeyK")
  await expect(settings).toHaveAttribute("data-focused", "true")
  // Centred in the window: a click on the scrim beside it takes it away
  // too, and the keys go back to the composer.
  const [sheet, middle] = await Promise.all([
    settings.boundingBox(),
    // The window's, not the settings' own.
    page.getByRole("main").first().boundingBox(),
  ])
  const edge = middle!.x + middle!.width
  expect(sheet!.x + sheet!.width / 2).toBeCloseTo(
    middle!.x + middle!.width / 2,
    0
  )
  await page.mouse.click(
    (sheet!.x + sheet!.width + edge) / 2,
    sheet!.y + sheet!.height / 2
  )
  await expect(settings).toHaveCount(0)
  await expect(composer).toBeFocused()
  await page.keyboard.press("Alt+KeyQ")
  await expect(composer).toBeVisible()
  // Alt+W closes a Pane again: in the new window one beside the Task's
  // Agent, which has no × and stays (row 56; #4248, #4495).
  const upper = page.locator("[data-next-card] [data-tabs='0']")
  const work = upper.getByRole("tab", { name: "Work", exact: true })
  await page.keyboard.press("Alt+KeyE")
  await work.click()
  await page.keyboard.press("Alt+KeyW")
  await expect(work).toHaveCount(0)
  await expect(composer).toBeVisible()
  await page.keyboard.press("Control+Alt+Shift+KeyK")

  // ↶ takes a line out.
  await settings
    .locator('[data-key="Alt+W"]')
    .getByRole("button", { name: "Reset Alt+W" })
    .click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toBe('[binds]\n# mine\n"Alt+Q" = "pane.close"\n')
})

test("the Sheet is the one top layer: it has the keys while it shows, Esc and Alt+W take it, and going to a Task, the overview or the Drawer puts it away (ADR 0102, decision 5)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await expect(composer).toBeFocused()
  const settings = settingsIn(page)
  const search = settings.getByRole("textbox", { name: "Search settings" })

  // Esc in the search clears it first, and the next takes the Sheet
  // away; the keys go back to the composer they came from. The settings
  // load with their first opening: once they show, / goes to the search.
  await openSettings(page)
  await expect(settings).toBeFocused()
  await expect(search).toBeVisible()
  await page.keyboard.press("/")
  await expect(search).toBeFocused()
  await page.keyboard.type("radius")
  await page.keyboard.press("Escape")
  await expect(search).toHaveValue("")
  await expect(settings).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(settings).toHaveCount(0)
  await expect(composer).toBeFocused()

  // A search result pressed goes as the row comes, and the keys stay in
  // the Sheet: Alt+W takes it away, not the draft behind it.
  await openSettings(page)
  await expect(settings).toBeFocused()
  await page.keyboard.press("/")
  await page.keyboard.type("radius")
  await settings
    .getByRole("button", { name: /look\.toml · tile\.radius$/ })
    .click()
  await expect(settings.locator('[data-key="tile.radius"]')).toBeVisible()
  await expect(settings).toBeFocused()
  await page.keyboard.press("Alt+KeyW")
  await expect(settings).toHaveCount(0)
  await expect(composer).toBeFocused()

  // The sidebar's gear goes to it where it is, and brings the keys back
  // in; opened from the gear, a button pressed on the way, Esc gives them
  // back to the draft's composer, where they were (ADR 0110, step 3).
  const gear = page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("button", { name: "Settings" })
  await openSettings(page)
  await gear.click()
  await expect(settings).toBeFocused()
  await page.keyboard.press("/")
  await expect(search).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(settings).toHaveCount(0)
  await gear.click()
  await expect(settings).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(settings).toHaveCount(0)
  await expect(composer).toBeFocused()
  await page.keyboard.type("hi")
  await expect(composer).toHaveText("hi")

  // From the Banda menu too.
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  await page.keyboard.press("Alt+KeyK")
  await menu.getByRole("combobox", { name: "Search" }).fill("Open the settings")
  await menu.getByRole("option", { name: /^Open the settings/ }).click()
  await expect(settings).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(settings).toHaveCount(0)
  await expect(composer).toBeFocused()

  // The overview takes the keys, and the Sheet goes. Opened over the
  // overview, the Sheet gives them back to it as it goes.
  await openSettings(page)
  await page.keyboard.press("Alt+KeyO")
  const overview = page.locator("[data-overview]")
  const finds = overview.getByRole("textbox", { name: "Find a Task or a Pane" })
  await expect(finds).toBeFocused()
  await expect(settings).toHaveCount(0)
  await openSettings(page)
  await expect(settings).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(settings).toHaveCount(0)
  await expect(finds).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(overview).toHaveCount(0)

  // A new Task puts it away, and types what comes next.
  await cardTask(window)
  await openSettings(page)
  await page.keyboard.press("Alt+Enter")
  await expect(settings).toHaveCount(0)
  const fresh = nextCard(page).getByRole("textbox", {
    name: "Message to Fake AI",
  })
  await expect(fresh).toBeFocused()
  await expect(fresh).toHaveText("")
  await page.keyboard.type("typed")
  await expect(fresh).toHaveText("typed")

  // A pick in the sidebar puts it away too, even of the Task in front.
  await page.keyboard.press("Enter")
  const row = lineOf(page, "typed")
  await expect(row).toBeVisible()
  await openSettings(page)
  // The Sheet stands in the window's centre, over the sidebar's far
  // side: the card is pressed at its near side, which shows.
  await row.click({ position: { x: 12, y: 12 } })
  await expect(settings).toHaveCount(0)
  // And in the Banda menu.
  await openSettings(page)
  await bandaMenu(page)
  const find = menu.getByRole("combobox", { name: "Search" })
  await find.fill("typed")
  await expect(menu.getByRole("option").first()).toContainText("typed")
  await find.press("Enter")
  await expect(menu).toBeHidden()
  await expect(settings).toHaveCount(0)

  // So does the drawer as it drops, which has the keys then.
  await openSettings(page)
  await page.keyboard.press("Alt+Backquote")
  const drawer = page.getByRole("dialog", { name: "Drawer" })
  await expect(drawer).toHaveAttribute("data-drawer")
  await expect(settings).toHaveCount(0)
  await expect(
    drawer.getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeFocused()
  // Opened over the dropped drawer, from the Banda menu, it stands over
  // it, and a press in it is its own.
  await page.keyboard.press("Alt+KeyK")
  await menu.getByRole("combobox", { name: "Search" }).fill("Open the settings")
  await menu.getByRole("option", { name: /^Open the settings/ }).click()
  await expect(settings).toBeFocused()
  await search.click()
  await expect(search).toBeFocused()
  await expect(settings).toBeVisible()
})

test("Usage never becomes a Pane: the draft's \"Or open\" and the card's + leave it out (ADR 0102, decision 5)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread } = await draftTask(window)
  const open = thread.getByRole("group", { name: "Or open" })
  await expect(open.getByRole("button", { name: "Terminal" })).toBeVisible()
  await expect(open.getByRole("button", { name: /Usage/ })).toHaveCount(0)

  const { card } = await cardTask(window)
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await expect(page.getByRole("menuitem", { name: "Terminal" })).toBeVisible()
  await expect(page.getByRole("menuitem", { name: /Usage/ })).toHaveCount(0)
})

test("Keys distinguishes an invalid line from a freed key and a command the card does not take (#5050)", async () => {
  const saved =
    '[binds]\n"Alt+W" = "pane.clos"\n"Alt+R" = "none"\n"Alt+J" = "workspace.go-1"\n'
  window = await startWindow({ files: { "config/keys.toml": saved } })
  const { page, dir } = window
  await cardTask(window)
  const settings = await openSettings(page)
  await toSection(settings, "Keys")
  const line = (key: string) => settings.locator(`[data-key="Alt+${key}"]`)
  await expect(line("W")).toContainText("Line ignored")
  await expect(line("R")).toContainText("goes to the Pane")
  await expect(line("J")).toContainText("Line ignored")
  expect(readFileSync(join(dir, "config/keys.toml"), "utf8")).toBe(saved)
})

test("inline key bindings keep the window and the sidebar apart (#5050)", async () => {
  const saved =
    'binds = { "Alt+W" = "none", sidebar = { "Alt+W" = "sidebar.archive-picked" } }\n'
  window = await startWindow({ files: { "config/keys.toml": saved } })
  const { page, dir } = window
  await cardTask(window)
  const settings = await openSettings(page)
  await toSection(settings, "Keys")
  const whole = settings.locator('[data-key="Alt+W"]')
  const side = settings.locator('[data-key^="binds.sidebar."]')
  await expect(whole).toContainText("goes to the Pane")
  await expect(side).toContainText("sidebar.archive-picked")
  await side.getByRole("button", { name: "Change Alt+W" }).click()
  await expect(side).toContainText("Press a key")
  await expect(whole).not.toContainText("Press a key")
  await page.keyboard.press("Escape")
  await expect(side).not.toContainText("Press a key")
  const read = () => readFileSync(join(dir, "config/keys.toml"), "utf8")
  expect(read()).toBe(saved)
  await side.getByRole("button", { name: "Change Alt+W" }).click()
  await page.keyboard.press("Alt+KeyJ")
  await expect(side.getByRole("button", { name: "Change Alt+J" })).toBeVisible()
  await expect(whole).toContainText("goes to the Pane")
  expect(read()).toContain('"Alt+W" = "none"')
  expect(read()).toContain('"Alt+J" = "sidebar.archive-picked"')
})

test("Keys: the main key moves Banda's keys, and the Person's lines with it (ADR 0068)", async () => {
  window = await startWindow({
    files: {
      "config/keys.toml":
        '[binds]\n"Alt+M" = "column.maximize"\n"Alt+F" = "none"\n"Alt+Y" = "pane.next-height"\n',
    },
  })
  const { page, dir } = window
  const file = join(dir, "config/keys.toml")
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const settings = await openSettings(page)
  await toSection(settings, "Keys")

  // The card kept the earlier key for width. Name its real owner in
  // both places and keep the Person's spelling in the file (#5050).
  await expect(settings.locator('[data-key="Alt+Y"]')).toContainText(
    "column.previous-width"
  )
  // Ctrl+Alt is written, and the lines that held Alt are shown to move:
  // Alt+M to Ctrl+Alt+M, and Alt+F's none goes.
  await settings.getByRole("radio", { name: /^Ctrl\+Alt/ }).click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toMatch(/^mod = "Ctrl\+Alt"\n/)
  await expect(settings).toContainText("3 of your keys hold Alt")
  await expect(
    settings.getByText("column.previous-width", { exact: true })
  ).toHaveCount(2)
  await expect(
    settings.getByText("pane.next-height", { exact: true })
  ).toHaveCount(0)
  await settings.getByRole("button", { name: "Move", exact: true }).click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toBe(
      'mod = "Ctrl+Alt"\n[binds]\n"Ctrl+Alt+M" = "column.maximize"\n"Ctrl+Alt+Y" = "pane.next-height"\n'
    )

  // Banda's keys read with it, and a mod that cannot be one is refused.
  await expect(settings).toContainText("Ctrl+Alt+Return")
  await settings.getByRole("radio", { name: /^Your own/ }).click()
  await settings.getByRole("button", { name: "Super", exact: true }).click()
  await expect(settings).toContainText("all three leave no key")
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toMatch(/^mod = "Ctrl\+Alt"\n/)
})

test("New terminal: Ctrl+Alt+Enter opens a shell, and its keys can be assigned, changed and freed", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/keys.toml")
  const { composer } = await cardTask(window)
  await expect(composer).toBeFocused()
  const screens = page.getByRole("region", { name: "Terminal screen" })
  // The Task's terminals, each a tab beside its Agent; the one in front
  // is drawn.
  const tabs = nextCard(page).locator("[data-carries]")

  // The default key opens a working shell in the focused Project. Another
  // press from the terminal opens another shell, rather than typing in it.
  await page.keyboard.press("Control+Alt+Enter")
  await expect(tabs).toHaveCount(1)
  await expect(screens).toHaveAttribute("data-state", "running")
  await screens.click()
  await page.keyboard.type("pwd > terminal-folder.txt")
  await page.keyboard.press("Enter")
  await expect
    .poll(() => textOf(join(dir, "root/Work/terminal-folder.txt")).trim())
    .toBe(join(dir, "root/Work"))
  await page.keyboard.press("Control+Alt+Enter")
  await expect(tabs).toHaveCount(2)
  await expect(screens).toHaveAttribute("data-state", "running")
  await page.keyboard.press("Alt+KeyW")
  await expect(tabs).toHaveCount(1)
  await page.keyboard.press("Alt+KeyW")
  await expect(tabs).toHaveCount(0)

  // New terminal is in the same key sheet as every other action. A key
  // assigned there is a line in Settings > Keys, ready to change.
  const settings = await openSettings(page)
  await toSection(settings, "Keys")
  await settings.getByRole("button", { name: "Open the key sheet" }).click()
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  await search.fill("New terminal")
  await expect(
    menu.getByRole("option", { name: /^New terminal/ })
  ).toBeVisible()
  await search.press("Tab")
  const acts = menu.getByRole("listbox", { name: "Actions" })
  await acts.getByRole("option", { name: "Add a key…" }).click()
  await search.press("F8")
  await expect(menu.getByRole("status")).toContainText(
    "F8 runs “New terminal” now"
  )
  await expect.poll(() => textOf(file)).toMatch(/^"?F8"? = "terminal.new"$/m)
  // The first clears the words.
  await search.press("Escape")
  await search.press("Escape")
  await expect(menu).toBeHidden()
  await settings
    .locator('[data-key="F8"]')
    .getByRole("button", { name: "Change F8" })
    .click()
  await page.keyboard.press("Control+Alt+KeyT")
  await expect
    .poll(() => textOf(file))
    .toContain('"Ctrl+Alt+T" = "terminal.new"')
  expect(textOf(file)).not.toMatch(/^"?F8"?\s*=/m)
  await expect(settings.locator('[data-key="Ctrl+Alt+T"]')).toContainText(
    "terminal.new"
  )
  await page.screenshot({ path: "test-results/settings-terminal-key.png" })
  await settings.getByRole("button", { name: "Close Settings" }).click()
  await expect(settings).toBeHidden()
  await composer.click()

  // The previous key is gone; the new one and the default both work.
  await page.keyboard.press("F8")
  await page.keyboard.press("Control+Alt+KeyT")
  await expect(tabs).toHaveCount(1)
  await expect(screens).toHaveAttribute("data-state", "running")
  await page.keyboard.press("Control+Alt+Enter")
  await expect(tabs).toHaveCount(2)
  await expect(screens).toHaveAttribute("data-state", "running")
  await page.keyboard.press("Alt+KeyW")
  await expect(tabs).toHaveCount(1)
  await page.keyboard.press("Alt+KeyW")
  await expect(tabs).toHaveCount(0)

  // Freeing its default leaves only the custom key in force, at once.
  await page.keyboard.press("Alt+KeyK")
  await search.fill("New terminal")
  await search.press("Tab")
  await acts.getByRole("option", { name: "Free Ctrl+Alt+Return" }).click()
  await expect(menu.getByRole("status")).toContainText(
    "Ctrl+Alt+Return goes to the Pane now"
  )
  await expect.poll(() => textOf(file)).toContain('"Ctrl+Alt+Return" = "none"')
  await expect(
    menu
      .getByRole("option", { name: /^New terminal/ })
      .locator("[data-slot=menu-key]")
  ).toHaveCount(1)
  // The first clears the words.
  await search.press("Escape")
  await search.press("Escape")
  await expect(menu).toBeHidden()
  await composer.click()
  await page.keyboard.press("Control+Alt+Enter")
  await page.keyboard.press("Control+Alt+KeyT")
  await expect(tabs).toHaveCount(1)
  await expect(screens).toHaveAttribute("data-state", "running")
})

test("Sharing: nothing on and no ID, then an ID as a switch turns on, and a Banda from a checkout never sends (ADR 0039)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/sharing.toml")
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const settings = await openSettings(page)
  await toSection(settings, "Sharing")

  const problems = settings.locator('[data-key="problems"]').getByRole("switch")
  await expect(problems).toHaveAttribute("aria-checked", "false")
  await expect(
    settings.locator('[data-key="usage"]').getByRole("switch")
  ).toHaveAttribute("aria-checked", "false")
  await expect(settings).toContainText("None while nothing is shared")
  await expect(settings).toContainText("Nothing sent.")
  await expect(settings).toContainText("This Banda runs from a checkout")

  await problems.click()
  await expect
    .poll(() => (existsSync(file) ? readFileSync(file, "utf8") : ""))
    .toMatch(/^problems = true$/m)
  const newId = settings.getByRole("button", { name: "New ID" })
  await expect(newId).toBeVisible()
  const id = readFileSync(join(dir, "state/sharing-id"), "utf8")
  await newId.click()
  await expect
    .poll(() => readFileSync(join(dir, "state/sharing-id"), "utf8"))
    .not.toBe(id)
  await page.screenshot({ path: "test-results/settings-sharing.png" })

  // All of it off: the ID goes.
  await problems.click()
  await expect(newId).toHaveCount(0)
  await expect(settings).toContainText("None while nothing is shared")
})

test("The first run asks to share once, nothing ticked, after the first Project; Continue writes the answer, nothing too (ADR 0039)", async () => {
  window = await startWindow({ asked: false })
  const { page, dir } = window
  const file = join(dir, "config/sharing.toml")
  // Its first Project, as the Person adds it.
  const folder = join(dir, "root", "Work")
  mkdirSync(folder, { recursive: true })
  window.banda("project", "add", folder)

  const ask = page.getByRole("dialog", { name: "Help make Banda better?" })
  await expect(ask).toBeVisible()
  const problems = ask.getByRole("checkbox").first()
  const usage = ask.getByRole("checkbox").nth(1)
  await expect(problems).not.toBeChecked()
  await expect(usage).not.toBeChecked()
  await expect(ask.getByRole("button")).toHaveText([
    /See exactly what is sent/,
    "Continue",
  ])
  await ask.getByRole("button", { name: /See exactly what is sent/ }).click()
  // The engine's own: the same code makes what goes.
  await expect(ask).toContainText('"event": "$exception"')
  await expect(ask).toContainText('"event": "day"')
  await expect(ask).toContainText('"distinct_id": "<a random ID>"')
  await page.screenshot({ path: "test-results/sharing-ask.png" })

  // Nothing ticked is an answer too, though the file's template says it.
  await ask.getByRole("button", { name: "Continue" }).click()
  await expect(ask).toHaveCount(0)
  const text = readFileSync(file, "utf8")
  expect(text).toMatch(/^problems = false$/m)
  expect(text).toMatch(/^usage = false$/m)
})

test("Terminal: terminal.toml's rows write the file, and a terminal open follows it (ADR 0047)", async () => {
  window = await startWindow({
    files: { "config/terminal.toml": '[cursor]\nstyle = "bar"\n' },
  })
  const { page, dir } = window
  const file = join(dir, "config/terminal.toml")
  const screen = await terminalIn(window)
  await screen.click()
  await page.keyboard.type("echo 'a -> b => c != d'")
  await page.keyboard.press("Enter")

  const settings = await openSettings(page)
  await toSection(settings, "Terminal")
  const ligatures = settings
    .locator('[data-key="ligatures"]')
    .getByRole("switch")
  await expect(ligatures).toHaveAttribute("aria-checked", "true")
  await expect(
    settings
      .locator('[data-key="cursor.style"]')
      .getByRole("radio", { name: "Bar" })
  ).toBeChecked()
  // A size the file leaves out is the look's: Auto, and no thumb at a
  // number it is not; a step of the slider writes one, by half pixels.
  const size = settings.locator('[data-key="size"]')
  await expect(size.getByRole("spinbutton", { name: "Size" })).toHaveAttribute(
    "placeholder",
    "Auto"
  )
  await size.getByRole("slider", { name: "Size" }).press("ArrowRight")
  await expect.poll(() => readFileSync(file, "utf8")).toMatch(/^size = 19\.5$/m)
  await page.screenshot({ path: "test-results/settings-terminal.png" })

  await ligatures.click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toMatch(/^ligatures = false$/m)
  await expect(ligatures).toHaveAttribute("aria-checked", "false")
  // The terminal stays running as its file changes under it.
  await expect(screen).toHaveAttribute("data-state", "running")
  await page.keyboard.press("Escape")
  await screen.click()
  await page.screenshot({ path: "test-results/terminal-toml.png" })
})

test("Layout shows the sidebar. Search finds and edits the Agent's steps and the tiles' heights, and shows the rules that tiling.toml keeps (#2742, walk 7)", async () => {
  window = await startWindow({
    files: {
      "config/tiling.toml":
        'flow = "free"\n\n[columns]\nheights = ["1/2"]\n\n' +
        '[rule.git.diff]\nwidth = "1/3"\nopens = "below"\n\n' +
        '[rule.terminal.terminal]\nwidth = "2/5"\n',
    },
  })
  const { page, dir } = window
  await cardTask(window)
  const written = () => readFileSync(join(dir, "config/tiling.toml"), "utf8")
  await page.setViewportSize({ width: 1440, height: 900 })
  const settings = await openSettings(page)
  const list = settings.getByRole("navigation", { name: "Settings sections" })
  await list.getByRole("button", { name: "Layout", exact: true }).click()
  await expect(settings.getByRole("tablist", { name: "Layout" })).toHaveCount(0)
  await expect(settings.getByRole("tab", { name: "Tiling" })).toHaveCount(0)
  await expect(settings.locator('[data-key="flow"]')).toHaveCount(0)
  await pictures(window, "next-layout", [1440])

  // The search finds the steps and the heights, and no row the new
  // window does not read.
  const field = settings.getByRole("textbox", { name: "Search settings" })
  await field.fill("flow")
  // Once the results show, none is the Flow.
  await expect(
    settings.getByRole("button", { name: / · / }).first()
  ).toBeVisible()
  await expect(settings.getByRole("button", { name: /· flow$/ })).toHaveCount(0)
  await find(settings, "columns.presets")
  await expect(settings.locator('[data-key="flow"]')).toHaveCount(0)
  await expect(settings.getByRole("tab", { name: "Tiling" })).toHaveCount(0)
  await pictures(window, "next-layout-search", [1440])
  // The Steps and the Heights are chips; the last one is not taken out.
  // They are the file's, so the search brings each (ADR 0149).
  const steps = settings.getByRole("list", { name: "Steps" })
  await expect(steps.getByRole("listitem")).toHaveText([
    "1/3",
    "1/2",
    "2/3",
    "1",
    "",
  ])
  await find(settings, "columns.heights")
  const heights = settings.getByRole("list", { name: "Heights" })
  await expect(heights.getByRole("listitem")).toHaveText(["1/2", ""])
  await expect(heights.getByRole("button", { name: /^Remove/ })).toHaveCount(0)
  await heights.getByRole("button", { name: "Add to Heights" }).click()
  const height = heights.getByRole("textbox", { name: "Add to Heights" })
  await height.fill("2/3")
  await height.press("Enter")
  await expect.poll(written).toContain('heights = ["1/2", "2/3"]')
  // The rules the file has now, a row each: the kind as it names itself,
  // then what the rule says. The file opens from their row alone.
  const diff = settings.locator('[data-key="rule.git.diff"]')
  await expect(diff).toContainText("Diff")
  await expect(diff).toContainText("a third wide, below")
  await expect(
    settings.locator('[data-key="rule.terminal.terminal"]')
  ).toContainText("2/5 wide")
  await expect(
    settings
      .locator('[data-key="rule"]')
      .getByRole("button", { name: "Open file" })
  ).toBeVisible()
  await expect(settings.getByRole("button", { name: "Open file" })).toHaveCount(
    1
  )
  // A chip is added where its size puts it; a share already there, not
  // twice; and Backspace on a chip takes it out.
  await find(settings, "columns.presets")
  const add = steps.getByRole("button", { name: "Add to Steps" })
  const adding = steps.getByRole("textbox", { name: "Add to Steps" })
  await add.click()
  await adding.fill("1/4")
  await adding.press("Enter")
  await expect
    .poll(written)
    .toContain('presets = ["1/4", "1/3", "1/2", "2/3", "1"]')
  await expect(add).toBeFocused()
  await add.click()
  await adding.fill("2/4")
  await adding.press("Enter")
  await expect(add).toBeFocused()
  await steps.getByRole("button", { name: "Remove 2/3" }).focus()
  await page.keyboard.press("Backspace")
  await expect.poll(written).toContain('presets = ["1/4", "1/3", "1/2", "1"]')
  await expect(steps.getByRole("listitem")).toHaveText([
    "1/4",
    "1/3",
    "1/2",
    "1",
    "",
  ])
  await add.click()
  await adding.fill("wide")
  await adding.press("Enter")
  await expect(
    settings.locator('[data-key="columns.presets"]').getByRole("alert")
  ).toContainText('"wide" is no width')
  await adding.press("Escape")
  expect(written()).toContain('presets = ["1/4", "1/3", "1/2", "1"]')

  expect(written()).toContain('flow = "free"')
  expect(written()).toContain('heights = ["1/2", "2/3"]')
  expect(written()).toContain('[rule.git.diff]\nwidth = "1/3"\nopens = "below"')
})

test("a dialog whose button is off as it opens leaves Settings open as it closes, with the keys in it (#3240)", async () => {
  window = await startWindow()
  const { page } = window
  // The message had the keys as a popup opened, so base-ui knows it.
  const { composer } = await cardTask(window)
  await composer.click()
  await page.keyboard.press("Alt+Space")
  await expect(page.getByRole("dialog", { name: "Banda menu" })).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(composer).toBeFocused()

  const settings = await openSettings(page)
  await toSection(settings, "Projects")
  const start = settings.getByRole("button", { name: "Back up…" })
  const phrase = page.getByRole("dialog", { name: "Your recovery phrase" })
  for (const close of [
    () => phrase.getByRole("button", { name: "Cancel" }).click(),
    () => page.mouse.click(5, 5),
  ]) {
    // Off while the engine makes the phrase.
    await start.click()
    await expect(phrase).toBeVisible()
    await close()
    await expect(phrase).toHaveCount(0)
    await expect(start).toBeEnabled()
    await expect(page.locator("[data-sheet]:focus-within")).toBeVisible()
  }
})

test("on a machine with other members, a key's field and a sign-in say that their Agents can read it (#3383)", async () => {
  window = await startWindow({ account: true })
  const { page, dir } = window
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar).toBeVisible()
  // A Codex Harness, whose accounts a gateway may pay for.
  const harnesses = join(dir, "config/harnesses.toml")
  writeFileSync(
    harnesses,
    `${readFileSync(harnesses, "utf8")}\n[[harness]]\nid = "codex"\n`
  )
  // `members.list` answers as the engine does, with `others` besides, and
  // counts its answers.
  let others: object[] = []
  let answered = 0
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    const asked = new Set<number>()
    socket.onMessage((message) => {
      const { method, id } = JSON.parse(String(message)) as {
        method?: string
        id: number
      }
      if (method === "members.list") asked.add(id)
      engine.send(message)
    })
    engine.onMessage((message) => {
      const said = JSON.parse(String(message)) as {
        type: string
        id?: number
        ok?: unknown[]
      }
      if (said.type !== "result" || !asked.has(said.id!) || !said.ok)
        return socket.send(message)
      socket.send(JSON.stringify({ ...said, ok: [...said.ok, ...others] }))
      answered += 1
    })
  })
  await page.reload()
  await expect(sidebar).toBeVisible()
  const key = "Agents of this machine’s members can read this key."
  const signIn = "Agents of this machine’s members can read this sign-in."
  const look = async (says: boolean) => {
    const settings = await openSettings(page)
    await toSection(settings, "Agents")
    await settings.getByRole("button", { name: "Add a Codex account" }).click()
    const adding = page.getByRole("dialog", { name: "Add a Codex account" })
    let had = answered
    await adding.getByRole("button", { name: /^Gateway/ }).click()
    await expect(adding.getByLabel("Key")).toBeVisible()
    await expect.poll(() => answered).toBeGreaterThan(had)
    await expect(adding.getByText(key)).toHaveCount(says ? 1 : 0)
    await adding.getByRole("button", { name: "Back" }).click()
    await page.keyboard.press("Escape")
    await expect(adding).toBeHidden()
    had = answered
    await settings.getByRole("button", { name: "Open Fake AI" }).click()
    await expect(
      settings.getByRole("button", { name: "Sign in with Fake browser" })
    ).toBeVisible()
    await expect.poll(() => answered).toBeGreaterThan(had)
    await expect(settings.getByText(signIn)).toHaveCount(says ? 1 : 0)
    await page.keyboard.press("Escape")
  }
  // Alone here, or with a viewer, whose Agents run nothing here: nothing
  // to say.
  await look(false)
  const ann = { person: crypto.randomUUID(), name: "Ann" }
  others = [{ ...ann, role: "viewer" }]
  await look(false)
  // A member, who may run Tasks.
  others = [{ ...ann, role: "member" }]
  await look(true)
})

test("an Account whose Person may not ask who is signed in is not said to fail to start (#3804)", async () => {
  window = await startWindow({ account: true })
  const { page } = window
  // The engine's answer to `harnesses.account`, refused as it refuses a
  // member of the machine, or as for a Harness that does not start.
  const member = {
    code: "forbidden",
    message: "Only the owner or an admin of this machine changes this.",
  }
  const broken = { code: "conflict", message: "Its program is gone." }
  let error = member
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    socket.onMessage((message) => {
      const { method, id } = JSON.parse(String(message)) as {
        method?: string
        id: number
      }
      const answer = (said: object) =>
        socket.send(JSON.stringify({ type: "result", id, ...said }))
      if (method === "harnesses.account") return answer({ error })
      // Who may not ask who is signed in still hears that it ended.
      if (method === "harnesses.sign_ins")
        return answer({ ok: [{ account: "fake", ends: 1 }] })
      engine.send(message)
    })
    engine.onMessage((message) => socket.send(message))
  })
  await page.reload()
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
  const settings = await openSettings(page)
  await toSection(settings, "Agents")
  const fake = settings.getByRole("group", { name: "Fake AI" })
  await expect(fake.getByText("Default")).toBeVisible()
  await expect(fake.getByText("Checking…")).toHaveCount(0)
  await expect(fake.getByText("Does not start")).toHaveCount(0)
  await expect(fake.getByText(/^Sign-in/)).toBeVisible()
  await expect(fake.getByRole("button", { name: "Sign in again" })).toHaveCount(
    0
  )
  await page.screenshot({ path: test.info().outputPath("card.png") })
  await settings.getByRole("button", { name: "Open Fake AI" }).click()
  await expect(
    settings.getByText(member.message, { exact: true })
  ).toBeVisible()
  await expect(settings.getByText(/does not start/)).toHaveCount(0)
  await page.screenshot({ path: test.info().outputPath("page.png") })

  // Any other refusal is of the Account, and is said so in both.
  error = broken
  await settings.getByRole("button", { name: "Check Fake AI again" }).click()
  await expect(
    settings.getByText(`Fake AI does not start: ${broken.message}`)
  ).toBeVisible()
  await settings.getByRole("button", { name: "Accounts", exact: true }).click()
  await expect(fake.getByText("Does not start")).toBeVisible()
})

test("Settings opened before the card is drawn, as just after a start, keeps the keys; the card takes them once Settings goes (#4563)", async () => {
  window = await startWindow()
  const { page } = window
  // A Task's card, which is drawn once the engine lists its Tasks.
  const { composer } = await cardTask(window)
  await composer.click()
  // With nothing over it, the card drawn at the start takes the keys.
  await expect(composer).toBeFocused()
  // It comes late, as another machine's Task does: after the reload, the
  // engine's answer to `agents.tasks` is held back until Settings shows.
  const late = await answersLate(page, "agents.tasks")
  await page.reload()
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
  const settings = await openSettings(page)
  await expect.poll(late.held).toBeGreaterThan(0)
  late.release()
  // The card is drawn under Settings, its tile the one in front, which
  // keeps the keys and stays.
  await expect(
    page.locator('[data-next-card] [data-tile][data-focused="true"]')
  ).toBeAttached()
  await expect(composer).toBeAttached()
  await page.waitForTimeout(300)
  await expect(settings).toBeVisible()
  await expect(composer).not.toBeFocused()
  await toSection(settings, "Appearance")
  // Gone, it leaves the keys to the card.
  await page.keyboard.press("Escape")
  await expect(settings).toBeHidden()
  await expect(composer).toBeFocused()
})

test("Settings opened from a Banda menu that stood before the card was drawn stay, and keep the keys (#4575)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await cardTask(window)
  const late = await answersLate(page, "workspaces.list")
  await page.reload()
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
  const menu = await bandaMenu(page)
  await expect.poll(late.held).toBeGreaterThan(0)
  const tile = page.locator('[data-next-card] [data-tile][data-focused="true"]')
  await expect(tile).toHaveCount(0)
  late.release()
  // The card is drawn under the menu, which keeps the keys.
  await expect(tile).toBeAttached()
  const search = menu.getByRole("combobox", { name: "Search" })
  await expect(search).toBeFocused()
  await search.fill("open the settings")
  await expect(menu.getByRole("option").first()).toContainText("settings")
  await page.keyboard.press("Enter")
  const settings = settingsIn(page)
  await expect(settings).toBeVisible()
  await page.waitForTimeout(300)
  await expect(settings).toBeVisible()
  await expect(composer).not.toBeFocused()
  // Gone, they leave the keys to the card.
  await page.keyboard.press("Escape")
  await expect(settings).toBeHidden()
  await expect(composer).toBeFocused()
})
