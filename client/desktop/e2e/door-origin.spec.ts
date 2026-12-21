/**
 * At a door, `/p/` and `/b/` share their address with Banda's own page,
 * which holds its pairing and opens the engine's API (P1-3, #2855): what
 * an Agent shows there, or a file of the Person's opened there, runs in no
 * origin of the page's. The desktop shows them on hosts of their own
 * (`window.spec.ts`), so these run at a door alone.
 */
import { expect, test } from "@playwright/test"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  agentSays,
  cardTask,
  projectId,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test.beforeEach(() => {
  test.skip(
    test.info().project.metadata.door !== true,
    "the desktop shows them on hosts of their own"
  )
})

test("at a door an Agent's Visual reads none of the page's storage, and the engine answers it nothing", async () => {
  window = await startWindow()
  const { page } = window
  const { card: thread, composer } = await cardTask(window)
  await composer.fill("wait")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()
  // The page keeps something of its own, as its pairing is kept.
  await page.evaluate(() => localStorage.setItem("banda-test", "the page's"))
  const socket = new URL(page.url())
  socket.protocol = "ws:"
  socket.pathname = "/ws"

  const html = `<!doctype html><p id="storage">…</p><p id="db">…</p><p id="api">…</p><script>
    const say = (id, text) => (document.getElementById(id).textContent = text)
    try { say("storage", "read " + localStorage.getItem("banda-test")) }
    catch (error) { say("storage", error.name) }
    try {
      const opened = indexedDB.open("banda")
      opened.onsuccess = () => say("db", "opened")
      opened.onerror = () => say("db", "refused")
    } catch (error) { say("db", error.name) }
    const ws = new WebSocket(${JSON.stringify(socket.href)})
    let heard = ""
    ws.onopen = () => ws.send(JSON.stringify({ id: 1, method: "projects.list", params: {} }))
    ws.onmessage = (message) => (heard += message.data)
    const done = () => say("api", /"result"|"ok"/.test(heard) ? "answered: " + heard : "no answer")
    ws.onclose = done
    ws.onerror = done
    setTimeout(done, 3000)
  </script>`
  await agentSays(window, "show_visual", { html, title: "Apart" })

  const inside = thread.locator('iframe[title="Apart"]').contentFrame()
  await expect(inside.locator("#storage")).toHaveText("SecurityError")
  await expect(inside.locator("#db")).not.toHaveText("opened")
  await expect(inside.locator("#db")).not.toHaveText("…")
  await expect(inside.locator("#api")).toHaveText("no answer", {
    timeout: 10_000,
  })
  expect(await inside.locator("html").evaluate(() => origin)).toBe("null")
})

test("a Visual whose page returns 404 asks for a fresh address only once", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window)
  await composer.fill("wait")
  await composer.press("Enter")
  await expect(card.getByText("Waiting.")).toBeVisible()

  // The first page works. Its replacement address is issued successfully
  // too, but is no longer good when the frame uses it.
  await page.clock.install()
  const paths = new Set<string>()
  let requests = 0
  await page.route("**/p/*", (route) => {
    paths.add(new URL(route.request().url()).pathname)
    requests++
    if (requests === 1 || requests === 3) return route.continue()
    return route.fulfill({
      status: 404,
      body: "Not found",
      contentType: "text/plain",
    })
  })
  const html = "<!doctype html><p>Ready</p>"
  await agentSays(window, "show_visual", { html, title: "Chart" })
  const frame = card.locator('iframe[title="Chart"]').contentFrame()
  await expect(frame.locator("p")).toHaveText("Ready")
  await page.clock.fastForward("51:00")
  await expect.poll(() => requests).toBe(3)
  await expect(frame.locator("p")).toHaveText("Ready")
  expect(paths.size).toBe(3)

  // At the next renewal both loads fail. Do not retry forever.
  await page.clock.fastForward("51:00")
  await expect(
    card.getByText("This machine gave no page for this Visual.")
  ).toBeVisible()
  expect(requests).toBe(5)
})

test("at a door a file opened by its address there runs nothing: an HTML file and an SVG", async () => {
  window = await startWindow()
  const { page, dir, banda } = window
  await cardTask(window)
  const project = join(dir, "root", "Work")
  writeFileSync(
    join(project, "page.html"),
    "<p>source</p><script>document.title = 'ran'</script>"
  )
  writeFileSync(
    join(project, "logo.svg"),
    `<svg xmlns="http://www.w3.org/2000/svg"><script>document.title = 'ran'</script></svg>`
  )
  const work = projectId(window, "Work")
  for (const path of ["page.html", "logo.svg"]) {
    const { ok } = JSON.parse(
      banda(
        "call",
        "bytes.issue",
        "--project",
        work,
        "--params",
        JSON.stringify({ path, use: "file" })
      )
    ) as { ok: { token: string } }
    const opened = await page.context().newPage()
    const answer = await opened.goto(new URL(`/b/${ok.token}`, page.url()).href)
    expect(answer?.status()).toBe(200)
    expect(answer?.headers()["content-security-policy"]).toBe(
      "default-src 'none'; sandbox"
    )
    // Its script never ran.
    expect(await opened.title()).not.toBe("ran")
    await opened.close()
  }
})
