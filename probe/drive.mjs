// The window, driven as a Person does (#5224): node drive.mjs <step>...
import { chromium } from "playwright-core"
import { writeFileSync } from "node:fs"
const out = process.env.PROBE ?? "/root/probe"
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222")
const page = browser.contexts().flatMap((c) => c.pages()).find((p) => !/^(devtools|https?:..example)/.test(p.url()))
const shot = async (name) => {
  writeFileSync(`${out}/${name}.txt`, await page.locator("body").ariaSnapshot().catch(String))
  await page.screenshot({ path: `${out}/${name}.png` }).catch(() => {})
}
for (const step of process.argv.slice(2)) {
  console.log(new Date().toISOString(), step.replace(/#.*/, "#…"))
  const [what, ...rest] = step.split("="); const arg = rest.join("=")
  if (what === "shot") await shot(arg)
  else if (what === "wait") await page.locator(arg).first().waitFor({ timeout: 60000 })
  else if (what === "click") await page.locator(arg).first().click({ timeout: 15000 })
  else if (what === "fill") {
    const [field, text] = arg.split("|")
    await page.locator(field).first().fill(text, { timeout: 15000 })
  } else if (what === "press") await page.keyboard.press(arg)
  else if (what === "type") await page.keyboard.type(arg)
  else if (what === "sleep") await page.waitForTimeout(Number(arg) * 1000)
}
await browser.close().catch(() => {})
process.exit(0)
