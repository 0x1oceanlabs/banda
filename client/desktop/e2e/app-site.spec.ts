import { execFileSync } from "node:child_process"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  bandaMenu,
  cardTab,
  draftTask,
  firstThread,
  startWindow,
  toSection,
  type Window,
} from "./window"

let window: Window
let site: Server | undefined
let folder: string | undefined

test.afterEach(async () => {
  await window?.close()
  site?.close()
  if (folder) rmSync(folder, { recursive: true, force: true })
})

/** Serves `pages` on 127.0.0.1; returns its address. */
async function serve(pages: Record<string, string>): Promise<string> {
  site = createServer((request, response) => {
    const body = pages[request.url ?? "/"]
    response.writeHead(body === undefined ? 404 : 200, {
      "content-type": "text/html",
    })
    response.end(body ?? "<title>Missing</title>")
  })
  await new Promise<void>((done) => site!.listen(0, "127.0.0.1", done))
  return `http://127.0.0.1:${(site.address() as AddressInfo).port}`
}

/** An App that is a site alone, whose address its Person gives: its
 * folder. */
function hubApp(): string {
  folder = mkdtempSync(join(tmpdir(), "banda-hub-"))
  const app = join(folder, "hub")
  mkdirSync(app)
  writeFileSync(
    join(app, "app.toml"),
    [
      'id = "hub"',
      'name = "Hub"',
      'about = "Rooms where people and Agents work."',
      'version = "0.1.0"',
      "api = 1",
      "",
      "[settings.server]",
      'about = "Your hub\'s address."',
      "",
      "[web]",
      'address = { setting = "server" }',
      "",
    ].join("\n")
  )
  return app
}

/** Runs `code` in the page of `view`; 0 while it cannot yet. */
function inPage(view: Locator, code: string): Promise<unknown> {
  return view.evaluate(
    (element, code) =>
      (
        element as unknown as {
          executeJavaScript: (code: string) => Promise<unknown>
        }
      )
        .executeJavaScript(code)
        .catch(() => 0),
    code
  )
}

test("an App that is a site opens as a Pane of its name with no address line; what its page opens goes to a browser, and a site that is away says so (ADR 0148, decision 4)", async () => {
  const address = await serve({
    "/": '<title>Rooms</title><h1>The hub</h1><a href="/elsewhere" target="_blank">Out</a>',
    "/elsewhere": "<title>Elsewhere</title><h1>Out of the App</h1>",
  })
  window = await startWindow()
  const { page } = window
  await draftTask(window)

  // Installed as its Person, or their Agent, does: with what it asks for.
  window.banda("app", "install", hubApp(), "--set", `server=${address}`)

  // The Banda menu finds it by its name, as an App.
  let menu = await bandaMenu(page)
  await menu.getByRole("combobox").fill("Hub")
  const row = menu.getByRole("option", { name: /^Hub 127\.0\.0\.1/ })
  await expect(row).toBeVisible()
  await row.click()

  // Its tab beside the Task says the App, and the Pane its site's host.
  // It has the two acts of a site, and no address to type in.
  const pane = page.getByRole("region", { name: "Hub" })
  const tab = cardTab(page, "Hub")
  await expect(tab).toHaveAttribute("aria-selected", "true")
  await expect(pane).toContainText(new URL(address).host)
  await expect(pane.getByRole("button", { name: "Reload" })).toBeVisible()
  await expect(pane.getByRole("textbox", { name: "Address" })).toHaveCount(0)
  const view = page.locator(`webview[src^="${address}"]`)
  await expect(view).toHaveCount(1)

  // What its page asks, the Pane asks its Person, as a browser's does.
  await expect
    .poll(() => inPage(view, 'setTimeout(() => alert("Hi")); 1'))
    .toBe(1)
  const asked = page.getByRole("dialog").filter({ hasText: "Hi" })
  await expect(asked).toBeVisible()
  await asked.getByRole("button", { name: "OK" }).click()
  await expect(asked).toHaveCount(0)

  // A page its site opens is no part of the App: a browser shows it.
  await expect
    .poll(() => inPage(view, 'document.querySelector("a").click(); 1'))
    .toBe(1)
  await expect(page.getByRole("region", { name: "Elsewhere" })).toBeVisible()
  await expect(tab).toBeVisible()

  // Its site away, the Pane says so in Banda's words, and tries again.
  await new Promise<void>((done) => {
    site!.closeAllConnections()
    site!.close(() => done())
  })
  site = undefined
  await pane.getByRole("button", { name: "Reload" }).click()
  await expect(pane.getByText("Hub does not answer")).toBeVisible()
  await expect(pane.getByRole("button", { name: "Try again" })).toBeVisible()

  // Installed again at another address, the same Pane goes there: the
  // menu opens no second one.
  const moved = await serve({ "/": "<title>Rooms</title><h1>Moved</h1>" })
  window.banda("app", "install", hubApp(), "--set", `server=${moved}`)
  menu = await bandaMenu(page)
  await menu.getByRole("combobox").fill("Hub")
  await menu.getByRole("option", { name: /^Hub 127\.0\.0\.1/ }).click()
  await expect(page.getByRole("region", { name: "Hub" })).toHaveCount(1)
  await expect(page.locator(`webview[src^="${moved}"]`)).toHaveCount(1)
  // Its page at the old address is let go: the browser's tab alone is
  // still there.
  await expect(page.locator(`webview[src^="${address}"]`)).toHaveCount(1)
})

test("Settings lists the Apps installed with where each came from, and one dialog changes what an App asks for (ADR 0148, decision 3)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  await firstThread(page)
  const app = hubApp()
  window.banda("app", "install", app, "--set", "server=https://old.example")

  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Installed Apps")
  const row = settings.locator('[data-key="hub"]')
  await expect(row).toContainText("Hub")
  await expect(row).toContainText(`0.1.0 · ${app}`)

  // Its dialog has what it is, and each thing it asks for as it is now.
  await row.getByRole("button", { name: "Settings of Hub" }).click()
  const dialog = page.getByRole("dialog", { name: "Hub settings" })
  await expect(dialog).toContainText("Rooms where people and Agents work.")
  const server = dialog.getByRole("textbox", { name: "Server" })
  await expect(server).toHaveValue("https://old.example")
  await expect(dialog).toContainText("Your hub's address.")
  // Nothing changed, nothing to save.
  const save = dialog.getByRole("button", { name: "Save" })
  await expect(save).toBeDisabled()

  // What the engine refuses, it says in its own words, and keeps asking.
  await server.fill("nowhere")
  await save.click()
  await expect(dialog.getByRole("alert")).toContainText("a site's address")

  await server.fill("https://new.example")
  await server.press("Enter")
  await expect(dialog).toBeHidden()
  const installed = JSON.parse(window.banda("call", "apps.installed", "{}"))
  expect(installed.ok[0].web).toBe("https://new.example")
  // The dialog opened again has what was saved.
  await row.getByRole("button", { name: "Settings of Hub" }).click()
  await expect(
    page
      .getByRole("dialog", { name: "Hub settings" })
      .getByRole("textbox", { name: "Server" })
  ).toHaveValue("https://new.example")
})

test("Add App looks at a git repository, shows what the App is and asks for, and installs it (ADR 0148, decisions 1 and 3)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  await firstThread(page)
  // The App's repository, a folder of this machine's.
  const repository = hubApp()
  const git = (...args: string[]) =>
    execFileSync(
      "git",
      ["-c", "user.name=Ada", "-c", "user.email=ada@example.com", ...args],
      { cwd: repository }
    )
  git("init", "--quiet")
  git("add", ".")
  git("commit", "--quiet", "-m", "Hub")

  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Installed Apps")
  await expect(settings).toContainText("No Apps yet.")
  await settings.getByRole("button", { name: "Add App…" }).click()

  // What is no repository is refused in the engine's words.
  let dialog = page.getByRole("dialog", { name: "Add an App" })
  const address = dialog.getByRole("textbox", { name: "Repository" })
  await address.fill(`${repository}-nowhere`)
  await address.press("Enter")
  await expect(dialog.getByRole("alert")).toBeVisible()

  // The App there: what it is, what it asks for and what it declares,
  // before anything is installed.
  await address.fill(repository)
  await address.press("Enter")
  dialog = page.getByRole("dialog", { name: "Add Hub" })
  await expect(dialog).toContainText("Rooms where people and Agents work.")
  await expect(dialog).toContainText("A site, shown in a Pane.")
  await expect(dialog).toContainText("It runs no code on this machine.")
  await expect(dialog).toContainText("It keeps no data.")
  expect(window.banda("app", "list").trim()).toBe("")
  // Add waits for what the App asks for.
  const add = dialog.getByRole("button", { name: "Add" })
  await expect(add).toBeDisabled()
  await dialog
    .getByRole("textbox", { name: "Server" })
    .fill("https://hub.example")
  await add.click()

  // It is in the list, from its repository, with what was given.
  await expect(dialog).toBeHidden()
  const row = settings.locator('[data-key="hub"]')
  await expect(row).toContainText(`0.1.0 · ${repository}`)
  const installed = JSON.parse(window.banda("call", "apps.installed", "{}"))
  expect(installed.ok[0].web).toBe("https://hub.example")
})
