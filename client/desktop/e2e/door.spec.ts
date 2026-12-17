import { generateKeyPairSync, randomBytes, sign } from "node:crypto"
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { challengeMessage } from "@banda/contract/door"
import { expect, type Page, test, type WebSocketRoute } from "@playwright/test"
import { shot } from "./arc"
import {
  doorOf,
  firstThread,
  send,
  startWindow,
  threadNamed,
  toSection,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** A browser at the machine's door: a window with no desktop behind its
 * page. */
async function atDoor({ app, page }: Window): Promise<{
  tab: Page
  door: string
}> {
  const { url } = await page.evaluate(() =>
    (
      globalThis as unknown as {
        banda: { engine: () => Promise<{ url: string }> }
      }
    ).banda.engine()
  )
  const door = doorOf(url)
  const [tab] = await Promise.all([
    app.waitForEvent("window"),
    app.evaluate(({ BrowserWindow }, door) => {
      const browser = new BrowserWindow({ show: false })
      void browser.loadURL(door)
    }, door),
  ])
  return { tab, door }
}

/** Lets in the browser `tab` at the door, as the Person allows it in
 * `window`. */
async function letIn({ page }: Window, tab: Page): Promise<void> {
  await expect(tab.locator("[data-pairing]")).toHaveAttribute(
    "data-pairing",
    "asked"
  )
  await page
    .locator("[data-devices-asking]")
    .getByRole("button", { name: "Allow", exact: true })
    .click()
}

test("a browser at this machine's door shows a code; the window asks the Person, and allowed there, the page is the window; removed, it asks again (ADR 0124, decisions 3 and 6; SE5)", async () => {
  test.setTimeout(120_000)
  window = await startWindow()
  const { page } = window
  const { composer } = await firstThread(page)
  await expect(composer).toBeVisible()
  const { tab, door } = await atDoor(window)
  const card = tab.locator("[data-pairing]")
  // The window, by its Thread's message box: there, if not on a screen,
  // as this browser's window is never shown.
  const shown = tab.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(card).toHaveAttribute("data-pairing", "asked")
  // Whose door it is, by the name the machine gives itself.
  await expect(card.getByRole("heading")).not.toHaveText(/^(Banda)?$/)
  const code = await card.getByLabel("Code").textContent()
  expect(code).toMatch(/^[0-9A-Z]{4}-[0-9A-Z]{4}$/)
  await expect(card).toContainText(
    "Allow this browser in Banda on a computer you already use."
  )
  await expect(card.getByRole("status")).toContainText(
    "Waiting for Allow · the code is good until"
  )
  // The window that is the Person here asks about it: who, the code its
  // screen shows, and the address of the page that asks.
  const question = page.locator("[data-devices-asking]")
  await expect(question).toHaveAttribute("data-devices-asking", code!)
  await expect(question.getByRole("heading")).toHaveText(/ wants to join /)
  await expect(question.getByLabel("Code")).toHaveText(code!)
  await expect(question).toContainText(
    `Browser · asked now · from ${new URL(door).host}`
  )
  // One machine is all this window reaches: nothing to choose between.
  await expect(question.getByRole("radio")).toHaveCount(0)
  // Not allowed, it is told so, and may ask again.
  await question.getByRole("button", { name: "Don't allow" }).click()
  await expect(question).toHaveCount(0)
  await expect(card).toHaveAttribute("data-pairing", "refused")
  // Its window is never shown, so the click is said to the button.
  await card.getByRole("button", { name: "Ask again" }).dispatchEvent("click")
  await expect(card).toHaveAttribute("data-pairing", "asked")
  // It asks under the name its field says; another name is another
  // asking, with a code of its own.
  const name = card.getByLabel("This browser")
  await expect(name).toHaveValue(/ on /)
  const before = await card.getByLabel("Code").textContent()
  await name.fill("The test's browser")
  await name.press("Enter")
  await expect(card.getByLabel("Code")).not.toHaveText(before!)
  await expect(card.getByLabel("Code")).toHaveText(/^[0-9A-Z]{4}-[0-9A-Z]{4}$/)
  const asked = (await card.getByLabel("Code").textContent())!

  // The Person allows it in the window: the page is the window, on
  // workspaces of its own (ADR 0127, decision 3).
  await expect(question).toHaveAttribute("data-devices-asking", asked)
  await expect(question.getByRole("heading")).toHaveText(
    /^The test's browser wants to join /
  )
  await question.getByRole("button", { name: "Allow", exact: true }).click()
  await expect(question).toHaveCount(0)
  await expect(page.getByText(/^The test's browser joined /)).toBeVisible()
  await expect(shown).toBeAttached({ timeout: 30_000 })
  await expect(card).toHaveCount(0)
  const listed = () =>
    JSON.parse(window.banda("devices", "list")).ok.devices as {
      id: string
      name: string
      kind: string
      origin?: string
    }[]
  const paired = listed().find((device) => device.kind === "browser")
  expect(paired).toMatchObject({
    name: "The test's browser",
    origin: new URL(door).origin,
  })

  // Opened again, it comes in as that device, with no code.
  await tab.reload()
  await expect(shown).toBeAttached({ timeout: 30_000 })
  expect(listed().filter((device) => device.kind === "browser")).toHaveLength(1)

  // Handed another machine it was let in on, the browser has it among
  // its machines by the name it was handed under, the page served again
  // so it may connect to that door; none answers there, so it is away.
  const far = {
    name: "far-machine",
    host_key: Buffer.alloc(32, 9).toString("base64url"),
    door: "https://far-machine.invalid",
    device: paired!.id,
  }
  const handing = JSON.stringify({ device: paired!.id, machines: [far] })
  // A mark on the page as it is now: gone once it is served again.
  await tab.evaluate(() => Object.assign(globalThis, { before: true }))
  window.banda("call", "network.hand", "--params", handing)
  // What it keeps for its next start, beside its key.
  const keeps = () =>
    tab.evaluate(
      () =>
        new Promise<{ name: string; door: string }[] | null>((done, failed) => {
          const opening = indexedDB.open("banda")
          opening.onerror = () => failed(opening.error)
          opening.onsuccess = () => {
            const read = opening.result
              .transaction("device")
              .objectStore("device")
              .get("machines")
            read.onerror = () => failed(read.error)
            read.onsuccess = () => done(read.result ?? null)
          }
        })
    )
  await expect
    .poll(() => keeps().catch(() => null), { timeout: 30_000 })
    .toMatchObject([{ name: far.name, door: far.door }])
  // Served again, under a policy that lets it connect to that door.
  await expect
    .poll(() => tab.evaluate(() => "before" in globalThis).catch(() => true), {
      timeout: 30_000,
    })
    .toBe(false)
  await expect(shown).toBeAttached({ timeout: 30_000 })
  const policy = await tab.evaluate(async () =>
    (await fetch("/", { headers: { accept: "text/html" } })).headers.get(
      "content-security-policy"
    )
  )
  expect(policy).toContain("wss://far-machine.invalid")

  // Settings → Devices lists who this machine lets in: its own window,
  // which pairs itself and is not removed, and the browser.
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Devices")
  const row = settings.locator(`[data-device="${paired!.id}"]`)
  await expect(row).toContainText("The test's browser")
  await expect(row).toContainText(`from ${new URL(door).host}`)
  const own = settings.locator("[data-device]", {
    hasText: "this machine's window",
  })
  await expect(own).toHaveCount(1)
  await expect(own.getByRole("button")).toHaveCount(0)
  // Removed there, the page drops at once and asks again.
  await row.getByRole("button", { name: /^Remove / }).click()
  const removal = page.getByRole("dialog", {
    name: "Remove The test's browser?",
  })
  await expect(removal.getByRole("radio")).toHaveCount(0)
  await removal
    .getByRole("button", { name: "Remove The test's browser" })
    .click()
  await expect(row).toHaveCount(0)
  await expect(card).toHaveAttribute("data-pairing", "asked", {
    timeout: 30_000,
  })
  await expect(card.getByLabel("This browser")).toBeVisible()
})

test("a code that ended while the page was away, as a phone ends it, is asked anew as the Person comes back, and that one lets it in (#2241)", async () => {
  window = await startWindow()
  const { composer } = await firstThread(window.page)
  await expect(composer).toBeVisible()
  const { tab } = await atDoor(window)
  await tab.setViewportSize({ width: 390, height: 844 })
  // The test says whether the page is in sight, as its window never is.
  await tab.addInitScript(() => {
    Object.defineProperty(document, "hidden", {
      get: () => "away" in globalThis,
    })
  })
  const look = (away: boolean) =>
    tab.evaluate((away) => {
      if (away) Object.assign(globalThis, { away })
      else Reflect.deleteProperty(globalThis, "away")
      document.dispatchEvent(new Event("visibilitychange"))
    }, away)
  const live = new Set<WebSocketRoute>()
  await tab.routeWebSocket(/.*/, (socket) => {
    live.add(socket)
    socket.connectToServer()
  })
  await tab.reload()
  const card = tab.locator("[data-pairing]")
  const code = card.getByLabel("Code")
  await expect(code).toHaveText(/^[0-9A-Z]{4}-[0-9A-Z]{4}$/)
  const first = await code.textContent()
  await look(true)
  for (const socket of live) await socket.close()
  await expect(card).toHaveAttribute("data-pairing", "lost")
  await look(false)
  await expect(card).toHaveAttribute("data-pairing", "asked")
  await expect(code).not.toHaveText(first!)
  await expect(card).toContainText("This is a new code.")
  await shot(tab, "door-new-code")
  await expect(window.page.locator("[data-devices-asking]")).toHaveAttribute(
    "data-devices-asking",
    (await code.textContent())!
  )
  await letIn(window, tab)
  await expect(card).toHaveCount(0, { timeout: 30_000 })
})

/** Puts another machine at the door of `tab` while `there()`: one with a
 * host key of its own, which it proves as a door does. `drop` ends the
 * connections there are, as a machine that goes does. */
async function anotherAt(tab: Page, there: () => boolean) {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519")
  const host_key = publicKey.export({ format: "jwk" }).x!
  const live = new Set<WebSocketRoute>()
  await tab.routeWebSocket(/.*/, (socket) => {
    live.add(socket)
    if (!there()) return void socket.connectToServer()
    const nonce = randomBytes(32).toString("base64url")
    const time = Date.now()
    const protocol = { min: 1, max: 1 }
    const said = challengeMessage(nonce, host_key, time, protocol)
    const sig = sign(null, Buffer.from(said), privateKey).toString("base64url")
    const type = "challenge"
    socket.send(JSON.stringify({ type, nonce, host_key, time, protocol, sig }))
  })
  return {
    drop: async () => {
      for (const socket of live) await socket.close().catch(() => {})
      live.clear()
    },
  }
}

test("another machine answers at the address of a browser's: the window in use stays and says so, a page that starts shows a card, and only the Person's press forgets the machine it paired with (#2057)", async () => {
  test.setTimeout(120_000)
  window = await startWindow()
  const { composer } = await firstThread(window.page)
  await expect(composer).toBeVisible()
  const { tab } = await atDoor(window)
  await tab.setViewportSize({ width: 1440, height: 900 })
  let there = false
  const another = await anotherAt(tab, () => there)
  await tab.reload()
  const card = tab.locator("[data-pairing]")
  // The window asks about the page as it is now, not as it was before.
  await expect(card).toHaveAttribute("data-pairing", "asked")
  await expect(window.page.locator("[data-devices-asking]")).toHaveAttribute(
    "data-devices-asking",
    (await card.getByLabel("Code").textContent())!
  )
  await letIn(window, tab)
  const shown = tab.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(shown).toBeAttached({ timeout: 30_000 })
  /** The machine this browser keeps as its own, by its host key. */
  const knows = () =>
    tab.evaluate(
      () =>
        new Promise<string | undefined>((done, failed) => {
          const opening = indexedDB.open("banda")
          opening.onerror = () => failed(opening.error)
          opening.onsuccess = () => {
            const read = opening.result
              .transaction("device")
              .objectStore("device")
              .get("door")
            read.onerror = () => failed(read.error)
            read.onsuccess = () => done(read.result?.hostKey)
          }
        })
    )
  const its = await knows()
  expect(its).toMatch(/^[\w-]{43}$/)
  const press = async (name: string, at = tab.locator("body")) => {
    // A mark on the page as it is now: gone once it is loaded again.
    await tab.evaluate(() => Object.assign(globalThis, { old: true }))
    await at.getByRole("button", { name }).dispatchEvent("click")
    await expect
      .poll(() => tab.evaluate(() => "old" in globalThis).catch(() => true))
      .toBe(false)
  }

  // The window in use: it stays, with what is written on it.
  await shown.fill("half a thought")
  there = true
  await another.drop()
  const toast = tab
    .getByRole("region", { name: "Notifications" })
    .getByRole("listitem")
  await expect(toast).toContainText("Another machine answers at this address.")
  await expect(shown).toHaveText("half a thought")
  await expect(card).toHaveCount(0)
  expect(await knows()).toBe(its)
  // While it lasts, the bar and the Pane say it in the card's words (#4088).
  const words = "Not the machine you paired with."
  await expect(tab.locator("[data-bar]").getByText(words)).toBeVisible()
  await expect(tab.locator("[data-machine-pill]")).toHaveText(words)
  await shot(tab, "door-another-toast", { toasts: true })

  // Loaded again, as the toast offers, it starts, and shows the card.
  await press("Reload", toast)
  await expect(card).toHaveAttribute("data-pairing", "another")
  await expect(card).toContainText("Not the machine you paired with")
  await expect(shown).toHaveCount(0)
  expect(await knows()).toBe(its)
  await shot(tab, "door-another-card")
  await press("Try again")
  await expect(card).toHaveAttribute("data-pairing", "another")
  expect(await knows()).toBe(its)
  // The machine it knows answers there again: nothing is asked.
  there = false
  await press("Try again")
  await expect(shown).toBeAttached({ timeout: 30_000 })
  await expect(card).toHaveCount(0)
  expect(await knows()).toBe(its)

  // Told to pair with what answers there, it forgets, and asks that one
  // as a first time. (The machine it knew would let its key in at once.)
  there = true
  await tab.reload()
  await expect(card).toHaveAttribute("data-pairing", "another")
  await press("Pair with it")
  await expect(card).toHaveAttribute("data-pairing", "asking")
  await expect(card.getByLabel("This browser")).toBeVisible()
  expect(await knows()).toBeUndefined()
})

test("a browser at a machine's door shows that machine's look and follows its files, in solid colours and in its own light or dark (ADR 0146, decision 4)", async () => {
  test.setTimeout(120_000)
  // A machine whose desk is glass, over a picture: what a tab has none of.
  const dir = mkdtempSync(join(tmpdir(), "banda-window-"))
  mkdirSync(join(dir, "config"), { recursive: true })
  copyFileSync(
    join(import.meta.dirname, "backdrop.png"),
    join(dir, "config/wall.png")
  )
  const lookToml = (more: string) =>
    `${more}\n[motion]\noff = true\n[desk]\nglass = true\nwallpaper = "wall.png"\n`
  const write = (more: string) =>
    writeFileSync(join(dir, "config/look.toml"), lookToml(more))
  window = await startWindow({
    dir,
    look: lookToml('theme = "banda"\nmode = "dark"'),
  })
  const { page } = window
  const { composer } = await firstThread(page)
  await expect(composer).toBeVisible()
  await expect(page.locator("html")).toHaveAttribute("data-glass", "")
  const { tab } = await atDoor(window)
  await letIn(window, tab)
  await expect(
    tab.getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeAttached({ timeout: 30_000 })

  /** The machine's look now, as `banda look` prints it. */
  const machine = () =>
    JSON.parse(window.banda("look")) as {
      schemes: Record<string, Record<string, string>>
    }
  const html = tab.locator("html")
  /** A variable the tab's root is painted with. */
  const painted = (name: string) =>
    html.evaluate(
      (root, name) => (root as HTMLElement).style.getPropertyValue(name),
      name
    )
  // The machine's theme in its mode, solid: no glass, and no picture
  // asked of a machine's file.
  await expect(html).toHaveClass(/\bdark\b/)
  await expect
    .poll(() => painted("--background"))
    .toBe(machine().schemes.dark!["--background"])
  await expect(html).not.toHaveAttribute("data-glass")
  expect(await painted("--desk-wallpaper")).toBe("")

  // A key of look.toml changed on the machine: the tab follows it.
  expect(await painted("--tile-border")).not.toBe("7px")
  write('theme = "banda"\nmode = "dark"\n[tile]\nborder = 7')
  await expect.poll(() => painted("--tile-border")).toBe("7px")
  // Another theme, in light.
  write('theme = "macos"\nmode = "light"')
  await expect(html).not.toHaveClass(/\bdark\b/)
  await expect
    .poll(() => painted("--background"))
    .toBe(machine().schemes.light!["--background"])
  await expect(html).not.toHaveAttribute("data-glass")
  // A machine that follows its system leaves light or dark to the tab's.
  write('theme = "macos"\nmode = "system"')
  await tab.emulateMedia({ colorScheme: "dark" })
  await expect(html).toHaveClass(/\bdark\b/)
  await expect
    .poll(() => painted("--background"))
    .toBe(machine().schemes.dark!["--background"])
  await tab.emulateMedia({ colorScheme: "light" })
  await expect(html).not.toHaveClass(/\bdark\b/)
})

test("Settings → Appearance in a browser at a machine's door says whose look it shows and the theme's name, and has no control a tab cannot work (ADR 0146, decision 4; #2111)", async () => {
  test.setTimeout(120_000)
  // A machine with a name of its own, a theme and glass.
  const dir = mkdtempSync(join(tmpdir(), "banda-window-"))
  mkdirSync(join(dir, "config"), { recursive: true })
  writeFileSync(join(dir, "config/machine.toml"), 'name = "studio"\n')
  window = await startWindow({
    dir,
    look: 'theme = "macos"\nmode = "dark"\n[motion]\noff = true\n[desk]\nglass = true\n',
  })
  const { page } = window
  const { composer } = await firstThread(page)
  await expect(composer).toBeVisible()
  const { tab } = await atDoor(window)
  await letIn(window, tab)
  await expect(
    tab.getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeAttached({ timeout: 30_000 })

  // A headless screen is small: the tab takes a laptop's size, so it has
  // the window's form and not the phone's.
  await tab.setViewportSize({ width: 1280, height: 800 })
  // The page takes the new form a moment after its size: a key pressed
  // before that goes to the phone's, which has no Settings to open.
  await expect(tab.locator("html[data-phone]")).toHaveCount(0)
  await tab.keyboard.press("Alt+Comma")
  const settings = tab.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Appearance")
  await expect(settings.locator("[data-shown-look]")).toHaveText(
    "This device shows studio's look. Change the theme in Banda's window on studio."
  )
  await expect(settings.locator('[data-key="theme"]')).toHaveText(
    /Theme.*Banda macOS · Dark/
  )
  // Nothing to pick, to switch, to open or to find.
  await expect(settings.getByRole("radio")).toHaveCount(0)
  await expect(settings.getByRole("switch")).toHaveCount(0)
  await expect(settings.locator("[data-settings-more]")).toHaveCount(0)
  await expect(settings.getByRole("button", { name: /^Open/ })).toHaveCount(0)
  await expect(settings.locator("[data-whose]")).toHaveCount(0)
  await settings.getByRole("textbox", { name: "Search settings" }).fill("glass")
  await expect(settings.getByText("No setting says “glass”.")).toBeVisible()

  // The desktop's own Appearance is as it was: its cards and its glass.
  await page.keyboard.press("Alt+Comma")
  const own = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(own, "Appearance")
  await expect(own.getByRole("switch", { name: "Glass" })).toBeChecked()
  await expect(own.locator('[data-theme="macos"]')).toBeChecked()
})

test("a browser let in for the first time tells of no Task that was done already, and of the next one that is (#3728)", async () => {
  test.setTimeout(120_000)
  window = await startWindow()
  const { composer } = await firstThread(window.page)
  await expect(composer).toBeVisible()
  const done = async (text: string) => {
    await send(window, text)
    return threadNamed(window, text)!.id
  }
  const old = [await done("first"), await done("second")]

  // What its page says it did with each call (`teller.ts`): what is news
  // there it toasts, or says where the Person is that it does not.
  const { tab } = await atDoor(window)
  const said: string[] = []
  tab.on("console", (message) => said.push(message.text()))
  const of = (task: string) =>
    said.filter((line) => line.includes("teller: ") && line.includes(task))
  const told = (task: string) =>
    of(task).filter((line) => /: (toasted|no toast, )/.test(line))
  await letIn(window, tab)
  await expect
    .poll(() => old.map((task) => of(task).length > 0), { timeout: 30_000 })
    .toEqual([true, true])
  const next = await done("third")
  await expect.poll(() => told(next), { timeout: 30_000 }).toHaveLength(1)
  expect(old.flatMap(told)).toEqual([])
})
