import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { firstThread, startWindow, type Window } from "./window"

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

test("an App that is a site opens as a Pane of its name with no address line; what its page opens goes to a browser, and a site that is away says so (ADR 0148, decision 4)", async () => {
  const address = await serve({
    "/": '<title>Rooms</title><h1>The hub</h1><a href="/elsewhere" target="_blank">Out</a>',
    "/elsewhere": "<title>Elsewhere</title><h1>Out of the App</h1>",
  })
  window = await startWindow()
  const { page } = window
  await firstThread(page)

  // Installed as its Person, or their Agent, does: with what it asks for.
  window.banda("app", "install", hubApp(), "--set", `server=${address}`)

  // The Banda menu finds it by its name, as an App.
  await page.keyboard.press("Alt+Space")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  await menu.getByRole("combobox").fill("Hub")
  const row = menu.getByRole("option", { name: /^Hub 127\.0\.0\.1/ })
  await expect(row).toBeVisible()
  await row.click()

  // Its header says the App and its site's host. It has the two acts of
  // a site, and no address to type in.
  const pane = page.getByRole("region", { name: "Hub" })
  await expect(pane.getByRole("heading", { name: "Hub" })).toBeVisible()
  await expect(pane).toContainText(new URL(address).host)
  await expect(pane.getByRole("button", { name: "Reload" })).toBeVisible()
  await expect(pane.getByRole("textbox", { name: "Address" })).toHaveCount(0)
  const view = page.locator(`webview[src^="${address}"]`)
  await expect(view).toHaveCount(1)

  // A page its site opens is no part of the App: a browser shows it.
  await expect
    .poll(() =>
      view.evaluate((element) =>
        (
          element as unknown as {
            executeJavaScript: (code: string) => Promise<unknown>
          }
        )
          .executeJavaScript('document.querySelector("a").click(); 1')
          .catch(() => 0)
      )
    )
    .toBe(1)
  await expect(page.getByRole("tab", { name: "Elsewhere" })).toBeVisible()
  await expect(pane.getByRole("heading", { name: "Hub" })).toBeVisible()

  // Its site away, the Pane says so in Banda's words, and tries again.
  await new Promise<void>((done) => {
    site!.closeAllConnections()
    site!.close(() => done())
  })
  site = undefined
  await pane.getByRole("button", { name: "Reload" }).click()
  await expect(pane.getByText("Hub does not answer")).toBeVisible()
  await expect(pane.getByRole("button", { name: "Try again" })).toBeVisible()
})
