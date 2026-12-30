/**
 * Each built-in theme in all four, light and dark, solid and over glass,
 * shot and compared with the shots kept in `shots/` (ADR 0100, decision 4).
 * The glass is made of a fixed backdrop, white, mid grey and black side
 * by side, the worst a wallpaper can be (decision 8), so a shot changes
 * only when Banda draws otherwise. Omarchy's theme is two of its own,
 * tokyo-night and catppuccin-latte, from the theme's test fixtures.
 *
 * Two pages more in Banda's own theme, solid: `@banda/ui`'s elements, and
 * the window with work in it. So a change to a button or a line of the
 * list shows its before and after in its pull request (#5777).
 *
 * The shots are CI's: fonts and their rendering differ machine to
 * machine, so elsewhere each look is shot into `test-results/themes/` for
 * eyes and not compared. For a change that means to show,
 * `scripts/bless-shots.sh <run>` keeps the shots a failed CI run made.
 */
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import { build } from "esbuild"
import {
  agentRuns,
  call,
  cardTask,
  detailsOf,
  draftTask,
  git,
  lineOf,
  nextCard,
  send,
  sized,
  startWindow,
  threadNamed,
  toastsOf,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** Omarchy's own themes, as platform/theme keeps them. */
const OMARCHY = resolve(
  import.meta.dirname,
  "../../../platform/theme/tests/fixtures/omarchy"
)

/** Each theme, and the Omarchy theme it shows for `omarchy`. */
const THEMES = [
  { theme: "banda", mode: "light" },
  { theme: "banda", mode: "dark" },
  { theme: "macos", mode: "light" },
  { theme: "macos", mode: "dark" },
  { theme: "omarchy", mode: "light", omarchy: "catppuccin-latte" },
  { theme: "omarchy", mode: "dark", omarchy: "tokyo-night" },
] as const

/** What a shot is compared with: CI's own, on CI's machine. */
const COMPARED = Boolean(process.env.CI)

/** The tokens the page shows once it shows a look: the ground, the desk,
 * the quiet text and the accent. */
const SHOWN = ["--background", "--desk", "--muted-foreground", "--primary"]

test("each built-in theme draws as it did, light and dark, solid and over glass", async () => {
  test.setTimeout(180_000)
  const dir = mkdtempSync(join(tmpdir(), "banda-window-"))
  const current = join(dir, "omarchy/current/theme")
  mkdirSync(current, { recursive: true })
  copyFileSync(join(OMARCHY, "tokyo-night.toml"), join(current, "colors.toml"))
  mkdirSync(join(dir, "config"), { recursive: true })
  copyFileSync(
    join(import.meta.dirname, "backdrop.png"),
    join(dir, "config/wall.png")
  )
  window = await startWindow({
    dir,
    look: lookToml("banda", "light", false),
    env: { BANDA_OMARCHY: current },
  })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  // Text, quiet text, a link, inline code, a list and a table, in the
  // Person's bubble and the reply.
  await composer.fill(
    [
      "A **theme** with `inline code` and [a link](https://example.com).",
      "- one\n- two",
      "| A | B |\n|---|---|\n| 1 | 2 |",
    ].join("\n\n")
  )
  await composer.press("Enter")
  await expect(thread.locator("[data-quotable] table")).toBeVisible()
  // Its Done stays in the Pane until a click there sees it (ADR 0096,
  // decision 3): the shots are of a Thread seen.
  await thread.locator("[data-quotable] table").click()
  await expect(
    page
      .getByRole("button", { name: /^Banda(:|$)/ })
      .locator('[data-slot="banda-mark"]')
  ).not.toHaveAttribute("data-look", "done")
  await page.evaluate(() => (document.activeElement as HTMLElement)?.blur())
  await page.mouse.move(640, 799)

  for (const { theme, mode, ...rest } of THEMES) {
    if ("omarchy" in rest)
      copyFileSync(
        join(OMARCHY, `${rest.omarchy}.toml`),
        join(current, "colors.toml")
      )
    for (const glass of [true, false]) {
      writeFileSync(join(dir, "config/look.toml"), lookToml(theme, mode, glass))
      await shows(page, window, mode, glass)
      await shot(`${theme}-${mode}-${glass ? "glass" : "solid"}`)
    }
  }
})

test("Banda UI's elements draw as they did, light and dark", async () => {
  window = await startWindow({ look: lookToml("banda", "light", false) })
  const { page } = window
  await sized(window, 1440)
  const { outputFiles } = await build({
    entryPoints: [
      resolve(import.meta.dirname, "../../ui/src/testing/elements.tsx"),
    ],
    bundle: true,
    write: false,
    format: "iife",
    jsx: "automatic",
    define: { "process.env.NODE_ENV": '"production"' },
    logLevel: "error",
  })
  await page.evaluate(outputFiles[0]!.text)
  await expect(page.getByRole("menuitem", { name: "Delete" })).toBeVisible()
  await inBoth("elements")
})

test("the window at work draws as it did, light and dark", async () => {
  test.setTimeout(120_000)
  window = await startWindow({ look: lookToml("banda", "light", false) })
  const { page, dir } = window
  await sized(window, 1440)
  // The list with a Task read, one at work and one that asks, in front:
  // its Question, and beside it its Plan and its changes.
  const read = await cardTask(window, "Read the notes")
  // Seen by a click there, so its line says it stands open, and not Done
  // or open as the click came before its reply or after.
  await read.card.getByText("You said: Read the notes").click()
  await expect(lineOf(page, "Read the notes")).toHaveAccessibleName(/Open/)
  const { card } = await cardTask(window, "Sort the list by name")
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "list.ts"), "export const by = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  writeFileSync(join(folder, "list.ts"), "export const by = 2\n")
  const steps = [
    { text: "Read how the list is made", state: "done" },
    { text: "Sort it", state: "in_progress" },
    { text: "Try it", state: "pending" },
  ]
  // Its session is up, whose pass keeps the Plan.
  await expect(card.getByText("You said: Sort the list by name")).toBeVisible()
  const kept = await agentRuns(
    window,
    ...["call", "agents.plan", "--params", JSON.stringify({ steps })]
  )
  expect(kept.code, kept.stderr).toBe(0)
  await send(window, "Run the tests and wait")
  call(window, "agents.ask", {
    task: threadNamed(window, "Sort the list by name")!.id,
    title: "Which names come first?",
    about: "The list holds people and folders.",
    choices: [
      { name: "Folders", note: "As a file list does.", pick: true },
      { name: "All by letter" },
    ],
  })
  const question = card.getByRole("group", { name: "Which names come first?" })
  await expect(question).toBeInViewport({ ratio: 1 })
  const details = detailsOf(page)
  await expect(details.getByRole("button", { name: /^Plan/ })).toHaveText(
    "Plan1 of 3"
  )
  await expect(details.getByRole("button", { name: /^Changes/ })).toHaveText(
    /\+1−1$/
  )
  await expect(toastsOf(page).getByRole("button")).toHaveCount(0)
  await page.evaluate(() => (document.activeElement as HTMLElement)?.blur())
  // "Worked for 0s", and "Fake AI asks · now".
  await inBoth("window", [
    card.getByText(/^Worked for /),
    question.getByText(/ asks · /),
  ])
})

/** Shoots the page in Banda's theme, solid, light and dark. */
async function inBoth(name: string, times: Locator[] = []) {
  const { page, dir } = window
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(join(dir, "config/look.toml"), lookToml("banda", mode, false))
    await shows(page, window, mode, false)
    await shot(`${name}-${mode}`, times)
  }
}

/** Shoots the page as `name`: compared with the shot kept, or for eyes.
 * `times` say how long ago or how long, and are masked. */
async function shot(name: string, times: Locator[] = []) {
  const { page } = window
  await page.evaluate(() => document.fonts.ready)
  const options = {
    animations: "disabled" as const,
    caret: "hide" as const,
    // The line's "now", and the card's "Open now", which turn to "1m".
    mask: [
      page.locator("[data-row] .tabular-nums"),
      nextCard(page)
        .locator("header")
        .getByText(/^Open /),
      ...times,
    ],
  }
  // A pixel differs at about 5 levels, not Playwright's 37: a denser
  // desk's tint moves it by 10 or so. A shot may differ in 100 pixels.
  if (COMPARED)
    await expect.soft(page).toHaveScreenshot(`${name}.png`, {
      ...options,
      threshold: 0.02,
      maxDiffPixels: 100,
    })
  else
    await page.screenshot({
      ...options,
      path: `test-results/themes/${name}.png`,
    })
}

/** The bar's right as Banda's, but the clock, whose day and time change
 * how wide the bar's right is as they pass. */
const RIGHT = `["workspaces.aside", "terminal.ports", "harnesses.limits", "notifications.recent"]`

/** look.toml of a theme in a mode, glass or solid, still. */
function lookToml(theme: string, mode: string, glass: boolean): string {
  return `theme = "${theme}"\nmode = "${mode}"\n[motion]\noff = true\n[desk]\nglass = ${glass}\nwallpaper = "wall.png"\n[bar]\nright = ${RIGHT}\n`
}

/** Waits until the page shows the look `banda look` resolves now: its
 * glass, and the scheme of `mode` over it. */
async function shows(page: Page, window: Window, mode: string, glass: boolean) {
  const look = JSON.parse(window.banda("look")) as {
    desk: { glass: boolean }
    schemes: Record<string, Record<string, string>>
  }
  expect(look.desk.glass).toBe(glass)
  const scheme = look.schemes[glass ? `${mode}_glass` : mode]!
  const wanted = SHOWN.map((name) => scheme[name])
  const html = page.locator("html")
  if (glass) await expect(html).toHaveAttribute("data-glass", "")
  else await expect(html).not.toHaveAttribute("data-glass")
  await expect
    .poll(() =>
      page.evaluate(
        (names) =>
          names.map((name) =>
            document.documentElement.style.getPropertyValue(name)
          ),
        SHOWN
      )
    )
    .toEqual(wanted)
}
