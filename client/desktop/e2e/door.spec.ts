import { generateKeyPairSync, randomBytes, sign } from "node:crypto"
import {
  chmodSync,
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { challengeMessage } from "@banda/contract/door"
import type { Role } from "@banda/contract"
import {
  expect,
  type Locator,
  type Page,
  type Request,
  type Route,
  test,
  type WebSocketRoute,
} from "@playwright/test"
import { shot } from "./arc"
import {
  call as callWork,
  cardTask,
  doorOf,
  leaveSidebar,
  lineOf,
  nextCard,
  pickerOf,
  placeOf,
  sidebarOf,
  toastsOf,
  projectId,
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

/** The page of the machine's door. */
async function doorAt({ page }: Window): Promise<string> {
  const { url } = await page.evaluate(() =>
    (
      globalThis as unknown as {
        banda: { engine: () => Promise<{ url: string }> }
      }
    ).banda.engine()
  )
  return doorOf(url)
}

/** A browser at the machine's door: a window with no desktop behind its
 * page. */
async function atDoor(window: Window): Promise<{
  tab: Page
  door: string
}> {
  const { app } = window
  const door = await doorAt(window)
  const [tab] = await Promise.all([
    app.waitForEvent("window"),
    app.evaluate(({ BrowserWindow }, door) => {
      const browser = new BrowserWindow({ show: false })
      void browser.loadURL(door)
    }, door),
  ])
  return { tab, door }
}

/** The window drawn in `tab`, by its side: in a tab of any size, a
 * phone's too, where no Thread is open. */
const drawn = (tab: Page): Locator => tab.locator("[data-next-side]")

/** Lets in the browser `tab` at the door, as the Person allows it in
 * `window`. */
async function letIn({ page }: Window, tab: Page): Promise<void> {
  const card = tab.locator("[data-pairing]")
  await expect(card).toHaveAttribute("data-pairing", "asked")
  // The window asks about the page as it is now, not as it was before.
  const asking = page.locator("[data-devices-asking]")
  await expect(asking).toHaveAttribute(
    "data-devices-asking",
    (await card.getByLabel("Code").textContent())!
  )
  await asking.getByRole("button", { name: "Allow", exact: true }).click()
}

test("a browser at this machine's door shows a code; the window asks the Person, and allowed there, the page is the window; removed, it asks again (ADR 0124, decisions 3 and 6; SE5)", async () => {
  test.setTimeout(120_000)
  window = await startWindow()
  const { page } = window
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const { tab, door } = await atDoor(window)
  const card = tab.locator("[data-pairing]")
  // The window, by its side: there, if not on a screen, as this browser's
  // window is never shown.
  const shown = drawn(tab)
  await expect(card).toHaveAttribute("data-pairing", "asked")
  // Both pages must load this checkout's build, even with an engine
  // compiled in another checkout (#5069). Vite names the entry by hash.
  const entry = 'script[type="module"][src]'
  const src = await page.locator(entry).getAttribute("src")
  expect(await tab.locator(entry).getAttribute("src")).toBe(src)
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
  const { composer } = await cardTask(window)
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
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const { tab } = await atDoor(window)
  await tab.setViewportSize({ width: 1440, height: 900 })
  let there = false
  const another = await anotherAt(tab, () => there)
  await tab.reload()
  const card = tab.locator("[data-pairing]")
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
    await tab.evaluate(() => Object.assign(globalThis, { before: true }))
    await at.getByRole("button", { name }).dispatchEvent("click")
    await expect
      .poll(() => tab.evaluate(() => "before" in globalThis).catch(() => true))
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

  // Its window's code long on its way, the card does not wait for it,
  // and the code that arrives later draws nothing over it (#4118).
  let arrive = () => {}
  const arrived = new Promise<void>((done) => (arrive = done))
  const code = /\/assets\/App-[^/]*\.js/
  await tab.route(code, async (route) => {
    await arrived
    await route.continue()
  })
  try {
    there = true
    await tab.reload()
    // Well before the page would say it is still loading, at 15 s.
    await expect(card).toHaveAttribute("data-pairing", "another", {
      timeout: 10_000,
    })
    const came = tab.waitForResponse(code)
    arrive()
    const answer = await came
    // The same module asked for settles once the window's code was read,
    // and what it draws is drawn right after.
    await tab.evaluate(
      (at) =>
        import(at).then(() => new Promise((done) => setTimeout(done, 500))),
      answer.url()
    )
    await expect(card).toHaveAttribute("data-pairing", "another")
    await expect(shown).toHaveCount(0)
  } finally {
    arrive()
    await tab.unroute(code)
  }

  // Told to pair with what answers there, it forgets, and asks that one
  // as a first time. (The machine it knew would let its key in at once.)
  await tab.reload()
  await expect(card).toHaveAttribute("data-pairing", "another")
  await press("Pair with it")
  await expect(card).toHaveAttribute("data-pairing", "asking")
  await expect(card.getByLabel("This browser")).toBeVisible()
  expect(await knows()).toBeUndefined()
})

test("where the window does not come after Allow, the page says what it waits for and goes on: its code that does not load, and a machine that does not answer (#2241)", async () => {
  test.setTimeout(180_000)
  window = await startWindow()
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const { tab } = await atDoor(window)
  await tab.setViewportSize({ width: 390, height: 844 })
  const card = tab.locator("[data-pairing]")
  const shown = drawn(tab)
  const code = /\/assets\/App-[^/]*\.js/
  await tab.route(code, (route) => route.fulfill({ status: 404 }))
  let door: "answers" | "drops" | "refuses" = "answers"
  const reason = { code: "forbidden", message: "No more devices come in here." }
  // The page's connections to its engine, to be cut as a machine gone.
  const sockets: WebSocketRoute[] = []
  await tab.routeWebSocket(/.*/, (socket) => {
    sockets.push(socket)
    const machine = socket.connectToServer()
    // Says its key, and why this device may not come in once the window
    // has asked all it asks at first: this stand-in of a socket throws at
    // what is sent as it closes, where a browser's own drops it.
    if (door === "refuses") {
      let challenged = false
      machine.onMessage((message) => {
        if (!challenged) socket.send(message)
        else
          setTimeout(
            () => socket.send(JSON.stringify({ type: "goodbye", reason })),
            1000
          )
        challenged = true
      })
    }
    // Heard once and gone, as over a phone's network: the window is away
    // within seconds, and never was in.
    if (door === "drops")
      machine.onMessage((message) => {
        socket.send(message)
        void socket.close()
      })
  })
  // The card that asks does not arrive either: an invitation in the address
  // stays there for the next try, and is taken once the card is here.
  const asks = /\/assets\/Pairing-[^/]*\.js/
  const invitation = `#${"h".repeat(43)}.${"s".repeat(43)}`
  // Not while the page starts still: it would read the invitation itself.
  await expect(card).toHaveAttribute("data-pairing", "asked")
  await tab.route(asks, (route) => route.fulfill({ status: 404 }))
  await tab.evaluate((hash) => void (location.hash = hash), invitation)
  await tab.reload()
  await expect(card).toHaveAttribute("data-pairing", "no-code", {
    timeout: 30_000,
  })
  expect(new URL(tab.url()).hash).toBe(invitation)
  await tab.unroute(asks)
  await tab.reload()
  await expect.poll(() => new URL(tab.url()).hash).toBe("")
  await tab.reload()
  await letIn(window, tab)
  await expect(card).toHaveAttribute("data-pairing", "no-code", {
    timeout: 30_000,
  })
  await expect(card).toContainText("Banda didn't load")
  await shot(tab, "door-no-code")
  // Left as it waits, be it now paired, its start did not break: only the
  // one under way is kept.
  const broken = () => tab.evaluate(() => localStorage.getItem("banda.starts"))
  await tab.reload()
  await expect(card).toHaveAttribute("data-pairing", "no-code", {
    timeout: 30_000,
  })
  expect(await broken()).toBe("1")
  await tab.unroute(code)
  // Loaded again over a slow network, its code is long on its way: the page
  // says so, and opens by itself as it arrives.
  let arrive = () => {}
  const arrived = new Promise<void>((done) => (arrive = done))
  await tab.route(code, async (route) => {
    // The page's own asking anew is answered: what it loads waits.
    if (route.request().resourceType() !== "fetch") await arrived
    await route.continue()
  })
  // Try again asks anew for what did not arrive before the page loads
  // again: WebKit gives a reload the failure it kept until then (#4134).
  const fetched: string[] = []
  const heard = (request: Request) => {
    if (code.test(request.url())) fetched.push(request.resourceType())
  }
  tab.on("request", heard)
  const again = card.getByRole("button", { name: "Try again" })
  await again.dispatchEvent("click")
  await expect(card).toHaveAttribute("data-pairing", "loading", {
    timeout: 30_000,
  })
  tab.off("request", heard)
  expect(fetched[0]).toBe("fetch")
  await shot(tab, "door-loading")
  // Pressed as the engine answers over the connection the page holds, it
  // loads the page again and asks the door nothing, which the window's
  // code may hold up on a network.
  let doorAsked = 0
  let askedBeforeLoad = -1
  const atDoorAsked = (url: URL) => url.pathname === "/"
  const askDoor = (route: Route) => {
    const kind = route.request().resourceType()
    if (kind === "document") askedBeforeLoad = doorAsked
    if (kind !== "fetch") return route.continue()
    doorAsked++
    return route.fulfill({ status: 502 })
  }
  await tab.route(atDoorAsked, askDoor)
  await Promise.all([tab.waitForEvent("load"), again.dispatchEvent("click")])
  expect(askedBeforeLoad).toBe(0)
  await tab.unroute(atDoorAsked)
  await expect(card).toHaveAttribute("data-pairing", "loading", {
    timeout: 30_000,
  })
  // Where the machine is gone from a network still there, it asks the door,
  // and the page is not loaded onto the browser's error: the card stays.
  door = "drops"
  for (const socket of sockets.splice(0)) await socket.close().catch(() => {})
  await tab.route(atDoorAsked, askDoor)
  doorAsked = 0
  await again.dispatchEvent("click")
  // The engine is asked first, for up to 5 s where it reconnects.
  await expect.poll(() => doorAsked, { timeout: 15_000 }).toBe(1)
  await expect(again).toBeEnabled()
  await expect(card).toHaveAttribute("data-pairing", "loading")
  door = "answers"
  await tab.unroute(atDoorAsked)
  arrive()
  await expect(shown).toBeAttached({ timeout: 45_000 })
  await expect(card).toHaveCount(0)

  // Closed within seconds, a window that was drawn counts as one that broke.
  const reload = async () => {
    await tab.evaluate(() => localStorage.removeItem("banda.starts"))
    await tab.reload()
  }

  // Its machine does not answer: it says so after a while, and opens by
  // itself as the machine answers.
  door = "drops"
  await reload()
  await expect(card).toHaveAttribute("data-pairing", "no-answer", {
    timeout: 30_000,
  })
  await shot(tab, "door-no-answer")
  // Its machine serves no page either, as a proxy before it says: the card
  // stays, and goes on asking.
  const atDoorsPage = (url: URL) => url.pathname === "/"
  let asked = 0
  await tab.route(atDoorsPage, (route) => {
    asked++
    return route.fulfill({ status: 502 })
  })
  await again.dispatchEvent("click")
  await expect.poll(() => asked).toBe(1)
  await expect(again).toBeEnabled()
  await expect(card).toHaveAttribute("data-pairing", "no-answer")
  await tab.unroute(atDoorsPage)
  door = "answers"
  await expect(shown).toBeAttached({ timeout: 45_000 })
  await expect(card).toHaveCount(0)

  // A paired page never draws the card that asks: what else its address
  // carries, as a push's, does not wait for it.
  await tab.route(asks, (route) => route.fulfill({ status: 404 }))
  await tab.evaluate(() => void (location.hash = "#go/elsewhere"))
  await reload()
  await expect(shown).toBeAttached({ timeout: 30_000 })
  await expect(card).toHaveCount(0)
  // Nor does an invitation of the machine it paired with already.
  const hostKey = await tab.evaluate(
    () =>
      new Promise<string>((done, failed) => {
        const opening = indexedDB.open("banda")
        opening.onerror = () => failed(opening.error)
        opening.onsuccess = () => {
          const kept = opening.result
            .transaction("device")
            .objectStore("device")
          const door = kept.get("door")
          door.onerror = () => failed(door.error)
          door.onsuccess = () => {
            opening.result.close()
            done(door.result.hostKey)
          }
        }
      })
  )
  const own = `#${hostKey}.${"s".repeat(43)}`
  await tab.evaluate((hash) => void (location.hash = hash), own)
  expect(new URL(tab.url()).hash).toBe(own)
  await reload()
  await expect(shown).toBeAttached({ timeout: 30_000 })
  await expect(card).toHaveCount(0)
  expect(new URL(tab.url()).hash).not.toBe(own)
  await tab.unroute(asks)

  // It answers, and says why not: its words, and no word of silence.
  door = "refuses"
  await reload()
  await expect(card).toHaveAttribute("data-pairing", "refused", {
    timeout: 30_000,
  })
  await expect(card).toContainText(reason.message)
  await shot(tab, "door-not-let-in")
  door = "answers"
  await again.dispatchEvent("click")
  await expect(shown).toBeAttached({ timeout: 30_000 })

  // A browser whose storage is blocked: the code arrived, so the page says
  // what failed, and not the connection.
  await tab.addInitScript(() => {
    IDBFactory.prototype.open = () => {
      throw new Error("No storage here.")
    }
  })
  await reload()
  await expect(card).toHaveAttribute("data-pairing", "failed")
  await expect(card).toContainText("No storage here.")
  await shot(tab, "door-failed")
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
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  await expect(page.locator("html")).toHaveAttribute("data-glass", "")
  const { tab } = await atDoor(window)
  await letIn(window, tab)
  await expect(drawn(tab)).toBeAttached({ timeout: 30_000 })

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
  const { composer } = await cardTask(window)
  await expect(composer).toBeVisible()
  const { tab } = await atDoor(window)
  await letIn(window, tab)
  await expect(drawn(tab)).toBeAttached({ timeout: 30_000 })

  // A headless screen is small: the tab takes a laptop's size, so it has
  // the window's form and not the phone's.
  await tab.setViewportSize({ width: 1280, height: 800 })
  // The page takes the new form a moment after its size: a key pressed
  // before that goes to the phone's, which has no Settings to open.
  await expect(tab.locator("html[data-phone]")).toHaveCount(0)
  // Its card's New Task takes the keys as it comes in, which takes away
  // a Sheet shown before it (#4575): the Settings wait for it.
  await expect(
    tab.getByRole("region", { name: "New", exact: true }).getByRole("textbox")
  ).toBeFocused({ timeout: 30_000 })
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
  const { composer } = await cardTask(window)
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

/** An engine that can invite another Person, each in a browser of their own. */
async function invitingWindow() {
  // A `tailscale` of the test's own, which says it serves this door.
  const dir = mkdtempSync(join(tmpdir(), "banda-window-"))
  mkdirSync(join(dir, "bin"))
  writeFileSync(
    join(dir, "bin/tailscale"),
    `#!/bin/sh
port=$(sed -n 's/.*"door": *\\([0-9]*\\).*/\\1/p' "$BANDA_STATE/engine.json")
printf '{"Web":{"team.example.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:%s"}}}}}' "$port"
`
  )
  chmodSync(join(dir, "bin/tailscale"), 0o755)
  window = await startWindow({
    dir,
    env: { PATH: `${join(dir, "bin")}:${process.env.PATH}` },
  })
  const call = (method: string, params = {}) =>
    (
      JSON.parse(window.banda("call", method, JSON.stringify(params))) as {
        ok: never
      }
    ).ok as unknown

  /** A browser of its own, which opens invitation `link` at this door. */
  const opens = async (link: string, who: string) => {
    const door = new URL(await doorAt(window))
    const at = `${door.origin}/${new URL(link).hash}`
    const [tab] = await Promise.all([
      window.app.waitForEvent("window"),
      window.app.evaluate(
        ({ BrowserWindow }, { at, who }) => {
          const browser = new BrowserWindow({
            show: false,
            webPreferences: { partition: who },
          })
          // Hidden, it would draw a frame or two a second, and a toast is
          // gone before the pointer comes to it.
          browser.showInactive()
          void browser.loadURL(at)
        },
        { at, who }
      ),
    ])
    await tab.setViewportSize({ width: 1280, height: 800 })
    await expect(tab.locator("[data-pairing]")).toHaveCount(0, {
      timeout: 30_000,
    })
    return tab
  }

  /** Gives the member `name` the role, as an admin does. */
  const gives = (name: string, role: Role) => {
    const members = call("members.list") as { person: string; name?: string }[]
    const { person } = members.find((one) => one.name === name)!
    call("members.role", { person, role })
  }
  /** Makes the member `name` a viewer: no invitation gives that role. */
  const lowers = (name: string) => gives(name, "viewer")
  return { call, opens, gives, lowers }
}

/** `tab`'s Settings, opened by its key. */
async function settingsOf(tab: Page) {
  // Its first card's composer takes the keys as it comes in, and closes
  // the Settings opened before it (#4575): they wait for it.
  await expect(
    tab.getByRole("textbox", { name: /^Message to / }).first()
  ).toBeFocused({ timeout: 30_000 })
  const settings = tab.getByRole("region", { name: "Settings", exact: true })
  await expect(async () => {
    await tab.keyboard.press("Alt+Comma")
    await expect(settings).toBeVisible({ timeout: 2_000 })
  }).toPass({ timeout: 30_000 })
  return settings
}

/** Anna writes too, from her own Window, so the Task can be closed. */
async function share(
  host: Awaited<ReturnType<typeof invitingWindow>>,
  title: string
) {
  const { call, opens } = host
  const { id } = call("network.invite", { role: "member", name: "Anna" }) as {
    id: string
  }
  const { links } = call("network.invitation", { id }) as { links: string[] }
  const anna = await opens(links[0]!, "anna")
  await lineOf(anna, title).click()
  await leaveSidebar(anna)
  const box = nextCard(anna).getByRole("textbox", {
    name: "Message to Fake AI",
  })
  await box.fill("also here")
  await box.press("Enter")
  await expect(
    nextCard(window.page).getByText("You said: also here")
  ).toBeVisible()
  return { anna, box }
}

test("Archive is personal in a shared Task, Close is for everyone and only Reopen restores the composer (#3425)", async () => {
  test.setTimeout(180_000)
  const host = await invitingWindow()
  const { page } = window
  const title = "shared notes"
  const { card, composer } = await cardTask(window, title)
  await expect(card.getByText("You said: shared notes")).toBeVisible()
  const menu = async (on: Page) => {
    await lineOf(on, title).click({ button: "right" })
    const showing = on.getByRole("menu", { name: "Task menu" })
    await expect(showing).toBeVisible()
    return showing
  }
  const close = (list: Locator) =>
    list.getByRole("menuitem", { name: "Close for everyone" })
  await expect(close(await menu(page))).toHaveCount(0)
  await page.keyboard.press("Escape")
  await leaveSidebar(page)

  const { anna, box } = await share(host, title)
  // Alt+S archives for the reader, with the same Undo as the menu (#5159).
  const personal = toastsOf(page)
    .getByRole("listitem")
    .filter({ hasText: "Archived for you" })
  await composer.click()
  await page.keyboard.press("Alt+KeyS")
  await expect(personal).toBeVisible()
  await expect(lineOf(page, title)).toHaveCount(0)
  await expect(lineOf(anna, title)).toBeVisible()
  await personal.getByRole("button", { name: "Undo" }).click()
  await expect(composer).toBeVisible()
  await expect(personal).toHaveCount(0)

  const mine = await menu(page)
  await expect(close(mine)).toBeVisible()
  await shot(page, "3425-shared-menu")
  await mine.getByRole("menuitem", { name: /^Archive/ }).click()
  await expect(personal).toBeVisible()
  await expect(lineOf(page, title)).toHaveCount(0)
  await expect(lineOf(anna, title)).toBeVisible()
  await personal.getByRole("button", { name: "Undo" }).click()
  await expect(composer).toBeVisible()

  // She closes it while we have a draft. It stays there to read,
  // with no way to rewind a message into a missing composer.
  const edit = card.getByRole("button", { name: "Edit from here" })
  await expect(edit.first()).toBeEnabled()
  await composer.fill("unfinished thought")
  await close(await menu(anna)).click()
  await expect(toastsOf(anna).getByText("Closed for everyone")).toBeVisible()
  const closed = card.getByRole("group", { name: "Closed", exact: true })
  await expect(closed).toContainText("Closed by Anna")
  await expect(edit).toHaveCount(0)
  await expect(composer).toHaveCount(0)
  await expect(lineOf(page, title)).toHaveCount(0)
  await shot(page, "3425-closed")
  // Selecting a reply in a closed Task still lets us copy it, with
  // no Quote button that would send it to a missing composer.
  const reply = card.getByText("You said: also here")
  await reply.evaluate(async (line) => {
    const selection = document.getSelection()!
    selection.selectAllChildren(line)
    // Quote checks the selection in the next frame.
    await new Promise<void>((done) =>
      requestAnimationFrame(() => requestAnimationFrame(() => done()))
    )
  })
  await expect(
    card.getByRole("button", { name: "Quote", exact: true })
  ).toHaveCount(0)
  await page.keyboard.press("Alt+KeyZ")
  await expect(
    page.getByRole("textbox", { name: "When it comes back" })
  ).toHaveCount(0)

  // Anna sees the same Task in the Archive. S cannot reopen it.
  await leaveSidebar(anna)
  await placeOf(sidebarOf(anna), "Archive").first().click()
  const archived = await menu(anna)
  await expect(
    archived.getByRole("menuitem", { name: /^Unarchive/ })
  ).toHaveCount(0)
  await anna.keyboard.press("Escape")
  await lineOf(anna, title).click()
  await leaveSidebar(anna)
  await expect(
    nextCard(anna).getByText("Closed by you", { exact: false })
  ).toBeVisible()
  await expect(box).toHaveCount(0)
  await anna.keyboard.press("Alt+KeyS")
  await expect(
    nextCard(anna).getByRole("group", { name: "Closed", exact: true })
  ).toBeVisible()
  // Anna reads the Task while closed, with no turn to edit. Reopen
  // restores Edit from here in her Window and our draft in ours.
  await anna.reload()
  const hers = nextCard(anna)
  await expect(hers.getByText(/Closed by you/)).toBeVisible()
  await closed.getByRole("button", { name: "Reopen" }).click()
  await expect(composer).toBeVisible()
  await expect(box).toBeVisible()
  await expect(
    hers.getByRole("button", { name: "Edit from here" }).first()
  ).toBeEnabled()
  await expect(composer).toHaveText("unfinished thought")
  await expect(edit.first()).toBeEnabled()
  await composer.fill("again")
  await composer.press("Enter")
  await expect(nextCard(anna).getByText("You said: again")).toBeVisible()

  // One window can keep its toast while the other reopens and closes
  // the Task again. Only the second Undo can take the new Close back.
  const undo = (on: Page) =>
    toastsOf(on)
      .getByRole("listitem")
      .filter({ hasText: /Closed(?: \d+)? for everyone/ })
      .getByRole("button", { name: "Undo" })
  await close(await menu(anna)).click()
  // Keep the toast while the other Window takes its turn.
  await undo(anna).hover()
  await expect(closed).toContainText("Closed by Anna")
  await closed.getByRole("button", { name: "Reopen" }).click()
  await expect(lineOf(anna, title)).toBeVisible()
  await close(await menu(page)).click()
  await undo(page).hover()
  await expect(lineOf(anna, title)).toHaveCount(0)
  await undo(anna).click()
  await expect(
    toastsOf(anna).getByText("This Task has changed since you closed it.")
  ).toBeVisible()
  // The Archive folded on reload. Her stale Undo left the second
  // Close there, and she can still open the card to read it.
  await placeOf(sidebarOf(anna), "Archive").first().click()
  await lineOf(anna, title).click()
  const second = nextCard(anna).getByRole("group", {
    name: "Closed",
    exact: true,
  })
  await expect(second).toBeVisible()
  await undo(page).click()
  await expect(composer).toBeVisible()
  await expect(box).toBeVisible()

  // The Task in front can be in Later too. Putting its reminder back
  // after Close must neither close the card again nor offer a new Undo.
  const thread = threadNamed(window, title)!.id
  callWork(window, "agents.later", { thread, someday: true })
  await leaveSidebar(page)
  await placeOf(sidebarOf(page), "Later").first().click()
  await close(await menu(page)).click()
  await expect(second).toBeVisible()
  await expect(composer).toHaveCount(0)
  await undo(page).click()
  await expect
    .poll(() => {
      const later = threadNamed(window, title)?.later
      return later?.someday && !later.woke
    })
    .toBe(true)
  await expect(composer).toBeVisible()
  await expect(box).toBeVisible()
  await expect(toastsOf(page).getByText("Later, someday")).toHaveCount(0)
})

test("a viewer's Task offers what reads it alone, by its card, its title and the keys (#4286)", async () => {
  test.setTimeout(120_000)
  const host = await invitingWindow()
  const title = "shared notes"
  await cardTask(window, title)
  const { anna } = await share(host, title)
  host.lowers("Anna")
  await anna.reload()

  const line = lineOf(anna, title)
  await line.click()
  const menu = anna.getByRole("menu")
  await line.click({ button: "right" })
  await expect(menu.getByRole("menuitem")).toHaveText([
    /^Open/,
    /^Open in a new tab/,
    /^Copy as Markdown/,
  ])
  await shot(anna, "task-viewer")
  await anna.keyboard.press("Escape")
  await expect(menu).toHaveCount(0)

  // Its title opens no menu, and no key opens a field or a picker.
  const front = nextCard(anna)
  await expect(front.getByText("You said: shared notes")).toBeVisible()
  await expect(front.getByRole("heading", { name: title })).toBeVisible()
  await expect(front.getByRole("button", { name: title })).toHaveCount(0)
  await anna.keyboard.press("F2")
  await anna.keyboard.press("Alt+z")
  await anna.waitForTimeout(500)
  await expect(anna.getByRole("textbox", { name: "Title" })).toHaveCount(0)
  await expect(pickerOf(anna)).toHaveCount(0)
})

test("a role changed while a member's window is open reaches its Tasks with no reload (#5470)", async () => {
  test.setTimeout(120_000)
  const host = await invitingWindow()
  const title = "shared notes"
  await cardTask(window, title)
  const { anna } = await share(host, title)
  const line = lineOf(anna, title)
  const menu = anna.getByRole("menu")
  const archive = menu.getByRole("menuitem", { name: /^Archive/ })
  /** Whether her Task's menu offers Archive, opened anew each time. */
  const offers = async () => {
    await line.click({ button: "right" })
    await expect(menu.getByRole("menuitem").first()).toBeVisible()
    const offered = (await archive.count()) > 0
    await anna.keyboard.press("Escape")
    await expect(menu).toHaveCount(0)
    return offered
  }
  expect(await offers()).toBe(true)
  host.gives("Anna", "viewer")
  await expect.poll(offers).toBe(false)
  host.gives("Anna", "member")
  await expect.poll(offers).toBe(true)
})

test("Close covers an open side chat and holds Try again and Continue until Reopen (#3425)", async () => {
  test.setTimeout(180_000)
  const host = await invitingWindow()
  const { page } = window
  await page.setViewportSize({ width: 1440, height: 900 })
  const title = "shared notes"
  const { card } = await cardTask(window, title)
  await expect(card.getByText("You said: shared notes")).toBeVisible()
  const { anna } = await share(host, title)

  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Side chat" }).click()
  const tiles = card.locator("[data-tile]")
  const main = tiles.filter({ hasText: "You said: shared notes" })
  const side = tiles.filter({ hasText: "Knows the Task up to here." })
  const box = (tile: Locator) =>
    tile.getByRole("textbox", { name: "Message to Fake AI" })
  await box(side).fill("a flaky one")
  await box(side).press("Enter")
  const retry = side.getByRole("button", { name: "Try again" })
  await expect(retry).toBeVisible()
  await box(side).fill("side draft")

  await box(main).fill("wait here")
  await box(main).press("Enter")
  await expect(main.getByText("Waiting.")).toBeVisible()
  await box(main).fill("when ready")
  await box(main).press("Control+Enter")
  const pending = main.getByRole("list", { name: "Waiting messages" })
  await expect(pending).toContainText("when ready")
  await main.getByRole("button", { name: "Stop", exact: true }).click()
  const resume = main.getByRole("button", { name: "Continue" })
  await expect(resume).toBeVisible()

  await lineOf(anna, title).click({ button: "right" })
  await anna.getByRole("menuitem", { name: "Close for everyone" }).click()
  const closed = (tile: Locator) =>
    tile.getByRole("group", { name: "Closed", exact: true })
  await expect(closed(main)).toContainText("Closed by Anna")
  await expect(resume).toHaveCount(0)
  await expect(pending).toContainText("when ready")
  await expect(retry).toHaveCount(0)
  await expect(closed(side)).toContainText("Closed by Anna")
  await expect(box(side)).toHaveCount(0)

  // After a reload the side chat too was read with Retry withheld.
  await page.reload()
  await expect(closed(side)).toContainText("Closed by Anna")
  await expect(closed(main)).toContainText("Closed by Anna")
  await closed(side).getByRole("button", { name: "Reopen" }).click()
  await expect(box(side)).toHaveText("side draft")
  await expect(resume).toBeVisible()
  await retry.click()
  await expect(side.getByText("You said: a flaky one")).toBeVisible()
  await resume.click()
  await expect(main.getByText("You said: when ready")).toBeVisible()

  // Close takes no new messages. Work already running in a side
  // chat keeps its Stop, even though its composer is gone.
  await box(side).fill("wait here")
  await box(side).press("Enter")
  await expect(side.getByText("Waiting.")).toBeVisible()
  await leaveSidebar(anna)
  await lineOf(anna, title).click({ button: "right" })
  await anna.getByRole("menuitem", { name: "Close for everyone" }).click()
  await expect(closed(side)).toContainText("Closed by Anna")
  await expect(box(side)).toHaveCount(0)
  const stop = closed(side).getByRole("button", { name: "Stop", exact: true })
  await expect(stop).toBeVisible()
  await stop.click()
  await expect(side.getByText("Stopped", { exact: true })).toBeVisible()
  await expect(stop).toHaveCount(0)
  await expect(closed(main)).toContainText("Closed by Anna")
  await expect(closed(side)).toContainText("Closed by Anna")
})

test("a member sees their own devices, invites one and removes it, a viewer sees theirs alone (#4060)", async () => {
  test.setTimeout(180_000)
  const { call, opens, lowers } = await invitingWindow()
  /** `tab`'s Settings, at Devices. */
  const devices = async (tab: Page) => {
    await expect(tab.locator("html[data-phone]")).toHaveCount(0)
    const settings = await settingsOf(tab)
    await toSection(settings, "Devices")
    return settings
  }

  const { id } = call("network.invite", { role: "member", name: "Lena" }) as {
    id: string
  }
  const { links } = call("network.invitation", { id }) as { links: string[] }
  const lena = await opens(links[0]!, "lena")
  const settings = await devices(lena)
  // Hers alone: not this window, which is the owner's.
  await expect(settings.locator("[data-device]")).toHaveCount(1)
  await expect(settings.getByText(/^Yours on/)).toBeVisible()
  await shot(lena, "devices-member")

  // Her phone comes in by an invitation of hers, and the dialog says so.
  await settings.getByRole("button", { name: "Invite a device…" }).click()
  const dialog = lena.locator("[data-invite]")
  await expect(dialog).toHaveAttribute("data-invite", "made")
  await opens((await dialog.getByText(/^https:/).textContent())!, "phone")
  await expect(dialog).toHaveAttribute("data-invite", "joined", {
    timeout: 30_000,
  })
  await dialog.getByRole("button", { name: "Done" }).click()
  await expect(settings.locator("[data-device]")).toHaveCount(2)
  await shot(lena, "devices-member-two")

  // She removes her phone, here alone. The browser she reads it on says
  // so, and is removed from another device of hers.
  const yours = settings.locator("[data-device]")
  await expect(yours.filter({ hasText: "this device" })).toHaveCount(1)
  const remove = settings.getByRole("button", { name: /^Remove .+…$/ })
  await expect(remove).toHaveCount(1)
  await remove.click()
  const sure = lena.getByRole("dialog")
  await shot(lena, "devices-member-remove")
  await sure.getByRole("button", { name: /^Remove .+[^…]$/ }).click()
  await expect(yours).toHaveCount(1)

  // Lowered to a viewer, she sees hers, and invites and removes none.
  lowers("Lena")
  await lena.reload()
  const read = await devices(lena)
  await expect(read.locator("[data-device]")).toHaveCount(1)
  await expect(read.getByRole("button", { name: /Invite|Remove/ })).toHaveCount(
    0
  )
  await shot(lena, "devices-viewer")
})

test("a tab changes what its engine lets it of the machine's settings: the owner's the machine's, a member's nothing, in the engine's words, and neither the machine's own window's (#4198)", async () => {
  test.setTimeout(180_000)
  const { call, opens } = await invitingWindow()
  /** A browser of its own, let in by invitation `params`, at Settings. */
  const comesIn = async (params: object, who: string) => {
    const { id } = call("network.invite", params) as { id: string }
    const { links } = call("network.invitation", { id }) as { links: string[] }
    const tab = await opens(links[0]!, who)
    await expect(tab.locator("html[data-phone]")).toHaveCount(0)
    const settings = await settingsOf(tab)
    return { tab, settings }
  }
  // Each names the machine, by the name its engine found for it.
  const ONLY_AN_ADMIN = /Only the owner or an admin of \S.* changes this\./
  const ITS_WINDOW =
    /This belongs to the window on \S.*: change it in Banda's app there\./

  // The owner's own browser changes what Banda sends, the machine's.
  // An invitation with no role is a device of the owner's own.
  const owner = await comesIn({}, "owner")
  await toSection(owner.settings, "Sharing")
  const sends = owner.settings.getByRole("switch")
  await expect(sends.first()).toBeVisible()
  await expect(owner.settings.getByText(ONLY_AN_ADMIN)).toHaveCount(0)
  // A tab has no file manager: it offers no file to open, the owner's no
  // more than a member's.
  const openFile = { name: "Open file" }
  await expect(owner.settings.getByRole("button", openFile)).toHaveCount(0)
  await shot(owner.tab, "settings-owner-tab")
  // Its sounds are the machine's own window's: said, and not offered.
  await toSection(owner.settings, "Notifications")
  await expect(owner.settings.getByText(ITS_WINDOW).first()).toBeVisible()
  await shot(owner.tab, "settings-owner-tab-sounds")
  await toSection(owner.settings, "Appearance")
  await expect(owner.settings.locator("[data-shown-look]")).toBeVisible()
  await shot(owner.tab, "settings-owner-tab-appearance")
  // Keys opens the key sheet, the page's own menu at its Actions, as the
  // desktop's does (#4447).
  await toSection(owner.settings, "Keys")
  await owner.settings
    .getByRole("button", { name: "Open the key sheet" })
    .click()
  const menu = owner.tab.getByRole("dialog", { name: "Banda menu" })
  await expect(menu.getByRole("option", { name: /^New Task/ })).toBeVisible()
  // Its picture once it has slid in.
  await menu.evaluate((it) =>
    Promise.all(it.getAnimations({ subtree: true }).map((a) => a.finished))
  )
  await shot(owner.tab, "tab-key-sheet")
  await owner.tab.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // A member's changes none of the machine's, and says why.
  const lena = await comesIn({ role: "member", name: "Lena" }, "lena")
  await toSection(lena.settings, "Sharing")
  await expect(lena.settings.getByText(ONLY_AN_ADMIN).first()).toBeVisible()
  await expect(lena.settings.getByRole("switch")).toHaveCount(0)
  await expect(lena.settings.getByRole("button", openFile)).toHaveCount(0)
  await shot(lena.tab, "settings-member-tab")
})

test("a tab at #one shows one Task's Thread and nothing of the window, with no composer where the place says so; a browser not let in sees the door's card, not the Thread (#4283)", async () => {
  test.setTimeout(180_000)
  window = await startWindow()
  await cardTask(window)
  await send(window, "Hello from the phone")
  const task = threadNamed(window, "Hello from the phone")!
  const project = projectId(window, "Work")
  /** The route of the Task's Thread, by its ID alone. */
  const one = `#one/${project}/agents.task/${task.id}`
  // The Thread with no composer: the place writes, as the phone's frame.
  const bare = `${one}/writes`

  // This machine's own browser, let in, then at #one.
  const { tab, door } = await atDoor(window)
  await letIn(window, tab)
  await expect(tab.locator("[data-pairing]")).toHaveCount(0, {
    timeout: 30_000,
  })
  await tab.setViewportSize({ width: 390, height: 844 })
  const at = async (route: string) => {
    await tab.evaluate((route) => {
      location.hash = route
      location.reload()
    }, route)
    await expect(tab.locator("[data-one]")).toBeVisible({ timeout: 30_000 })
  }
  await at(bare)
  const shown = tab.locator("[data-one]")
  await expect(shown).toContainText("You said: Hello from the phone")
  // Nothing of the window: no tile, sidebar or list; no composer, and
  // nothing in focus to raise a phone's keyboard.
  await expect(tab.locator("[data-tile], [data-stack]")).toHaveCount(0)
  await expect(tab.getByRole("complementary")).toHaveCount(0)
  await expect(tab.getByRole("textbox")).toHaveCount(0)
  expect(await tab.evaluate(() => document.activeElement?.tagName)).toBe("BODY")
  await expect(tab).toHaveTitle(/Hello from the phone/)
  await tab.emulateMedia({ colorScheme: "light" })
  await shot(tab, "one-thread-light", { at: { x: 0, y: 0 } })
  await tab.emulateMedia({ colorScheme: "dark" })
  await shot(tab, "one-thread-dark", { at: { x: 0, y: 0 } })
  await tab.emulateMedia({ colorScheme: "light" })
  // Where the place does not write, the same Thread draws its composer.
  await at(one)
  await expect(
    tab.getByRole("textbox", { name: "Message to Fake AI" })
  ).toHaveCount(1)

  // A browser the machine has not let in meets its door, not the Thread.
  const [stranger] = await Promise.all([
    window.app.waitForEvent("window"),
    window.app.evaluate(
      ({ BrowserWindow }, at) => {
        const browser = new BrowserWindow({
          show: false,
          webPreferences: { partition: "stranger" },
        })
        void browser.loadURL(at)
      },
      `${new URL(door).origin}/${bare}`
    ),
  ])
  await expect(stranger.locator("[data-pairing]")).toBeVisible({
    timeout: 30_000,
  })
  await expect(stranger.locator("[data-one]")).toHaveCount(0)
  await expect(stranger.getByText("Hello from the phone")).toHaveCount(0)
})

/** Lena, a member with an Account of Claude Code's of her own beside the
 * machine's, whose sign-ins end tomorrow, and `more` entries. */
async function lenaComesIn(
  {
    call,
    opens,
  }: Pick<Awaited<ReturnType<typeof invitingWindow>>, "call" | "opens">,
  more = ""
) {
  const harnesses = join(window.dir, "config/harnesses.toml")
  const listed = readFileSync(harnesses, "utf8")
  const command = /^command = .*$/m.exec(listed)![0]
  const entry = (id: string, name: string, more = "") => {
    const home = join(window.dir, `home-${id}`)
    mkdirSync(home)
    const claudeAiOauth = {
      accessToken: "at",
      refreshToken: `rt-${id}`,
      accountUuid: id,
      refreshTokenExpiresAt: Date.now() + 86_400_000,
    }
    writeFileSync(
      join(home, ".credentials.json"),
      JSON.stringify({ claudeAiOauth })
    )
    return `\n[[harness]]\nid = "${id}"\nof = "claude"\nname = "${name}"\n${command}\nenv = { CLAUDE_CONFIG_DIR = ${JSON.stringify(home)}, FAKE_AGENT_HOME = ${JSON.stringify(home)} }\n${more}`
  }
  const { id } = call("network.invite", { role: "member", name: "Lena" }) as {
    id: string
  }
  const { links } = call("network.invitation", { id }) as { links: string[] }
  const lena = await opens(links[0]!, "lena")
  let person = ""
  await expect(() => {
    const members = call("members.list") as { person: string; name?: string }[]
    person = members.find((one) => one.name === "Lena")!.person
  }).toPass({ timeout: 10_000 })
  writeFileSync(
    harnesses,
    listed +
      entry("work", "Work Claude") +
      entry("lenas", "Lena's Claude", `person = "${person}"\n`) +
      more.replaceAll("$command", command)
  )
  return { lena, person }
}

test("a member is offered of the machine's Accounts what is theirs to do, and signs in to their own (#5526)", async () => {
  test.setTimeout(120_000)
  const { call, opens } = await invitingWindow()
  const { lena, person } = await lenaComesIn({ call, opens })
  const settings = await settingsOf(lena)
  await toSection(settings, "Agents")

  // The list: where new Tasks start is to read, and nothing of the
  // machine's is offered to add.
  const starts = settings.getByRole("group", { name: "New Tasks" })
  await expect(
    starts.getByText(/Only the owner or an admin of \S.* changes this\./)
  ).toBeVisible()
  await expect(starts.getByRole("combobox")).toHaveCount(0)
  await expect(
    settings.getByRole("button", { name: /^Add an Agent that speaks ACP/ })
  ).toHaveCount(0)
  await expect(settings.getByText("Available to add")).toHaveCount(0)
  await expect(
    settings.getByRole("button", { name: "Add a Fake AI account" })
  ).toHaveCount(0)
  await expect(
    settings.getByRole("button", { name: "Add a Claude Code account" })
  ).toBeVisible()
  const work = settings.getByRole("group", { name: "Work Claude" })
  await expect(work.getByText("Not signed in")).toBeVisible()
  await expect(work.getByRole("button")).toHaveCount(1)
  const hers = settings.getByRole("group", { name: "Lena's Claude" })
  await expect(hers.getByRole("button", { name: "Sign in" })).toBeVisible()
  const strip = settings.getByRole("status", { name: "Sign-ins that end soon" })
  await expect(strip.getByText("Lena's Claude tomorrow")).toBeVisible()
  await expect(strip.getByText(/Work Claude/)).toHaveCount(0)
  await shot(lena, "agents-member")

  // The machine's Account is to read.
  await work.getByRole("button", { name: "Open Work Claude" }).click()
  await expect(
    settings.getByText(/^Only the owner or an admin of \S.* changes this\.$/)
  ).toHaveCount(1)
  await expect(work.getByRole("button")).toHaveText(["Accounts"])
  await expect(work.getByRole("switch")).toHaveCount(0)
  await expect(work.getByRole("textbox")).toHaveCount(0)
  await shot(lena, "agents-member-machines")
  await work.getByRole("button", { name: "Accounts" }).click()

  // Renew goes to her own, where she signs in.
  await strip.getByRole("button", { name: "Renew sign-ins" }).click()
  await expect(
    hers.getByText("Agents of this machine’s members can read this sign-in.")
  ).toBeVisible()
  await expect(hers.getByRole("textbox")).toHaveCount(1)
  await shot(lena, "agents-member-own")
  await hers.getByRole("button", { name: "Fake browser" }).click()
  await expect(hers.getByRole("button", { name: "Sign out" })).toBeVisible()

  // Made an admin, she is offered the machine's with no reload.
  await hers.getByRole("button", { name: "Accounts" }).click()
  call("members.role", { person, role: "admin" })
  await expect(starts.getByRole("combobox")).toHaveCount(2)
  await expect(work.getByRole("button")).toHaveCount(2)
  await work.getByRole("button", { name: "Open Work Claude" }).click()
  await expect(work.getByRole("switch")).toHaveCount(1)
})

test("a member adds an Account by the ways that are theirs, and starts a Task on it; a viewer adds none (#5529)", async () => {
  test.setTimeout(120_000)
  const { call, opens, lowers } = await invitingWindow()
  // Each Harness's own entry, which a new Account is made after.
  const of = (id: string) =>
    `\n[[harness]]\nid = "${id}"\n$command\nenv = { FAKE_AGENT_HOME = ${JSON.stringify(window.dir)} }\n`
  const { lena } = await lenaComesIn(
    { call, opens },
    of("claude") + of("codex")
  )
  const settings = await settingsOf(lena)
  await toSection(settings, "Agents")
  const dialog = lena.getByRole("dialog", { name: /^Add a .+ account$/ })
  const add = (name: string) =>
    settings.getByRole("button", { name: `Add a ${name} account` })

  // Codex's one way is a new sign-in: nothing to choose.
  await add("Codex").click()
  await expect(dialog.getByText("1 of 2 · Name and emblem")).toBeVisible()
  await expect(dialog.getByRole("button", { name: "Back" })).toHaveCount(0)
  await shot(lena, "add-member-codex")
  await dialog.getByRole("button", { name: "Cancel" }).click()

  await add("Claude Code").click()
  await expect(dialog.getByText("How does this account pay?")).toBeVisible()
  await expect(
    dialog.getByRole("button", { name: /^Subscription/ })
  ).toBeVisible()
  await expect(dialog.getByRole("button", { name: /^API/ })).toBeVisible()
  await expect(dialog.getByRole("button", { name: /^Gateway/ })).toHaveCount(0)
  await shot(lena, "add-member-claude")
  await dialog.getByRole("button", { name: /^Subscription/ }).click()
  await expect(dialog.getByText("1 of 2 · Name and emblem")).toBeVisible()
  await dialog.getByRole("textbox", { name: "Account name" }).fill("Second")
  await dialog.getByRole("button", { name: "Connect account" }).click()
  await expect(dialog.getByText(/^Second is connected\./)).toBeVisible()
  await expect(
    dialog.getByRole("button", { name: "Fake browser" })
  ).toBeVisible()
  await shot(lena, "add-member-sign-in")
  await dialog.getByRole("button", { name: "Done" }).click()
  await expect(settings.getByRole("group", { name: "Second" })).toBeVisible()

  // A Task of hers starts where this says, not on the machine's default.
  await expect(
    settings.getByText("New Tasks start on Lena's Claude")
  ).toBeVisible()
  await settings.getByRole("button", { name: "Close" }).click()
  const box = nextCard(lena).getByRole("textbox", { name: /^Message to / })
  await box.fill("whose is it")
  await box.press("Enter")
  // Hers is not signed in yet, so it asks her, and not the machine's.
  await expect(
    nextCard(lena).getByText("Lena's Claude needs you to sign in.")
  ).toBeVisible()

  lowers("Lena")
  await lena.reload()
  const read = await settingsOf(lena)
  await toSection(read, "Agents")
  await expect(read.getByRole("group", { name: "Work Claude" })).toBeVisible()
  await expect(read.getByRole("button", { name: /^Add / })).toHaveCount(0)
})
