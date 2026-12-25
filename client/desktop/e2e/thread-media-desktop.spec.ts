/**
 * Run in the desktop's window alone. Those that run at a door too are in
 * `thread-media.spec.ts` (`AT_THE_DOOR`, playwright.config.ts).
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  bytesUrl,
  draftTask,
  startWindow,
  type Window,
  openWork,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Pane gets a URL for any file the Person opens, served as what it is and never as a page; a reply's media stays media", async () => {
  window = await startWindow()
  const { app, dir } = window
  await draftTask(window)
  const folder = join(dir, "root", "Work")
  writeFileSync(join(folder, "page.html"), "<script>alert(1)</script>")
  writeFileSync(join(folder, "data.bin"), "bytes")
  const project = (
    JSON.parse(window.banda("call", "projects.list")) as {
      ok: { id: string; folder: string }[]
    }
  ).ok.find((one) => one.folder === folder)!
  // A Pane's URL, and a reply's, from its session's engine: a reply's
  // asks for media alone (ADR 0106, step 4c).
  const ask = async (leaf: "files" | "agents", path: string) =>
    bytesUrl(window!, project.id, path, leaf === "files" ? "file" : "media")
  const served = (url: string) =>
    app.evaluate(async ({ net }, url) => {
      const response = await net.fetch(url)
      return {
        type: response.headers.get("content-type"),
        sandbox: response.headers.get("content-security-policy"),
        text: await response.text(),
      }
    }, url)
  for (const [path, type, text] of [
    ["page.html", "text/plain; charset=utf-8", "<script>alert(1)</script>"],
    [join(folder, "data.bin"), "application/octet-stream", "bytes"],
  ]) {
    const url = await ask("files", path)
    expect(url, path).toMatch(/^app:\/\/files\//)
    expect(await served(url!), path).toEqual({
      type,
      sandbox: "default-src 'none'; sandbox",
      text,
    })
  }
  expect(await ask("files", "absent.txt")).toBeNull()
  expect(await ask("agents", "page.html")).toBeNull()
})

test("markdown renders Mermaid and math in the look's light and dark, keeping code and escaped currency as text", async () => {
  window = await startWindow({ look: 'mode = "light"\n' })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill(
    String.raw`Inline $E = mc^2$.

$$
\frac{1}{2} + \sqrt{4} = 2.5
$$

Price: \$10.

Code: \`$x$\`.

\`\`\`mermaid
flowchart LR
  A[Request] --> B[Check] --> C[Thread]
\`\`\`
`.replaceAll("\\`", "`")
  )
  await composer.press("Enter")
  const markdown = thread.locator('[data-slot="markdown"]')
  await expect(markdown.locator(".katex")).toHaveCount(2)
  await expect(markdown.locator(".katex-display")).toHaveCount(1)
  await expect(markdown.locator("annotation").first()).toHaveText("E = mc^2")
  await expect(
    markdown.locator("code").filter({ hasText: "$x$" })
  ).toBeVisible()
  await expect(
    markdown.getByText("Price: $10.", { exact: false })
  ).toBeVisible()
  const diagram = markdown
    .getByRole("img", { name: "Mermaid chart" })
    .locator("svg")
  await expect(diagram).toBeVisible()
  await expect(diagram).toContainText("Request")
  await expect(diagram).toContainText("Check")
  const light = await diagram
    .locator(".node rect")
    .first()
    .evaluate((rect) => getComputedStyle(rect).fill)
  await page.screenshot({ path: "test-results/20-diagrams-light.png" })
  writeFileSync(join(window.dir, "config/look.toml"), 'mode = "dark"\n')
  await expect(page.locator("html")).toHaveClass(/dark/)
  await expect
    .poll(() =>
      diagram
        .locator(".node rect")
        .first()
        .evaluate((rect) => getComputedStyle(rect).fill)
    )
    .not.toBe(light)
  await expect(markdown.locator(".katex")).toHaveCount(2)
  await page.screenshot({ path: "test-results/20-diagrams-dark.png" })
  expect(
    await markdown
      .locator(".katex")
      .first()
      .evaluate((el) => getComputedStyle(el).fontFamily)
  ).toContain("KaTeX_Main")
  // KaTeX's stylesheet fits the markup it drew: the exponent is smaller.
  const size = (text: string) =>
    markdown
      .locator(".katex-html")
      .first()
      .locator("span", { hasText: new RegExp(`^${text}$`) })
      .last()
      .evaluate((el) => parseFloat(getComputedStyle(el).fontSize))
  expect(await size("2")).toBeLessThan(await size("E"))
  // Larger, a diagram is a picture in Quick Look, Files' image view, not
  // a fullscreen of Streamdown's (#3636).
  await expect(
    markdown.getByRole("button", { name: "View fullscreen" })
  ).toHaveCount(0)
  await markdown.getByRole("button", { name: "Quick Look" }).last().click()
  const peek = page.locator("[data-peek]")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await expect(peek.locator('img[src^="data:image/svg+xml"]')).toBeVisible()
  await page.screenshot({ path: "test-results/20-diagram-quick-look.png" })
  await page.keyboard.press("Escape")
  await expect(peek).toBeHidden()

  // An invalid diagram remains a readable error; the Thread stays usable.
  await composer.fill("Broken diagram:\n\n```mermaid\nnotARealDiagram\n```")
  await composer.press("Enter")
  await expect(thread.getByText(/Mermaid Error:/)).toBeVisible()
  await expect(composer).toBeEditable()
})

test("a tool's images show under its line, enlarge on a click, and remain after a reload", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("tool images raw")
  await composer.press("Enter")
  await expect(thread.getByText("The screenshots are ready.")).toBeVisible()
  for (let pass = 0; pass < 2; pass++) {
    await openWork(thread)
    const tool = thread.getByRole("button", {
      name: "Screenshot result",
      exact: true,
    })
    const images = thread.getByRole("button", {
      name: "Quick Look An image",
      exact: true,
    })
    // The pictures show before the line is opened; its text once it is.
    await expect(images).toHaveCount(2)
    await expect(thread.getByText("Before the screenshot.")).toBeHidden()
    await tool.click()
    await expect(images).toHaveCount(2)
    await expect(thread.getByText("Before the screenshot.")).toBeVisible()
    await expect(thread.getByText("After the screenshot.")).toBeVisible()
    await expect(thread.getByText(/^Image could not be shown:/)).toBeVisible()
    await expect
      .poll(() =>
        images
          .first()
          .locator("img")
          .evaluate((img: HTMLImageElement) => img.naturalWidth)
      )
      .toBeGreaterThan(0)
    await images.first().click()
    const preview = page.getByRole("region", { name: "Quick Look: An image" })
    await expect(
      preview.getByRole("img", { name: "An image", exact: true })
    ).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(preview).toBeHidden()
    await page.screenshot({ path: `test-results/21-tool-images-${pass}.png` })
    if (pass === 0) {
      await page.reload()
      await expect(thread.getByText("The screenshots are ready.")).toBeVisible()
    }
  }
})

test("a look at the screen is a line with its picture under it, out of its turn's fold (ADR 0155, decision 5)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("look at the screen")
  await composer.press("Enter")
  await expect(thread.getByText("I looked at the screen.")).toBeVisible()
  await expect(
    thread.getByText("Looked at the screen · 2880 × 1800")
  ).toBeVisible()
  const picture = thread.getByRole("button", {
    name: "Quick Look An image",
    exact: true,
  })
  await expect(picture).toBeVisible()
  await picture.click()
  await expect(
    page.getByRole("region", { name: "Quick Look: An image" })
  ).toBeVisible()
})
