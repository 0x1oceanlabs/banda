/**
 * Run and Sign in on arc (ADR 0106, decision 4; the `run` and `sign-in`
 * roads), on arc.ts's arc, 40 ms away a round trip: a reply's Run opens
 * arc's terminal beside the Thread and runs its line; while arc is away it
 * is refused at once, no Pane opens and nothing runs once arc is back. A
 * sign-in that needs a terminal runs in arc's; one that needs a browser
 * says to sign in on arc for now (#1240). The same-path job runs this spec
 * with arc in a mount namespace of its own. With BANDA_E2E_SHOTS set to a
 * folder, it leaves pictures of what it checks.
 */
import {
  createReadStream,
  existsSync,
  openSync,
  closeSync,
  writeSync,
  readdirSync,
} from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import { type Arc, newArc, put, SHOTS, shot, withArc } from "./arc"
import {
  atDoor,
  agentCalls,
  agentRuns,
  openTask,
  read,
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
const TITLE = "Bench the hosts"

/** The window and arc's Thread open from its line; with
 * `account`, its first turn failed as its Person must sign in on arc. */
async function onArc({
  account = false,
}: { account?: boolean | "codex" } = {}) {
  arc = newArc({ latency: 40, account })
  stopArc = await arc.start()
  const folder = join(arc.code.arc, "banda")
  put(arc.disk(folder), { "who.txt": "arc\n" })
  const project = JSON.parse(arc.banda("project", "add", folder)).ok
    .id as string
  arc.send(project, TITLE)
  await expect
    .poll(() => arc!.states(project).find(([one]) => one === TITLE)?.[1])
    .toBe(account ? "failed" : "done")
  window = await withArc(arc)
  const { page } = window
  const thread = await openTask(page, TITLE)
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(composer).toBeVisible()
  return { page, thread, composer, folder, project }
}

/** A reply on arc with one line of a shell: its Run. */
async function replied(thread: Locator, composer: Locator, line: string) {
  // The reply starts with “You said: ”, so a fence cannot.
  await composer.fill(`Some code:\n\n\`\`\`sh\n${line}\n\`\`\``)
  await composer.press("Enter")
  const block = thread.locator("[data-quotable] [data-streamdown=code-block]")
  const run = block.getByRole("button", { name: "Run", exact: true })
  await expect(run).toBeVisible()
  return run
}

/** The pill on arc's Thread. */
const pillOf = (thread: Locator) =>
  thread.locator("[data-machine-pill] [role=status]")

/** Cuts arc off, and waits until the window says so. */
async function cut(thread: Locator) {
  arc!.blackhole(true)
  await expect.poll(() => arc!.applies()?.hole).toBe(true)
  await expect(pillOf(thread)).toHaveText("arc is away", { timeout: 60_000 })
}

/** Brings arc back, and waits until the window says so. */
async function back(thread: Locator) {
  arc!.blackhole(false)
  await expect(pillOf(thread)).toHaveCount(0, { timeout: 90_000 })
}

test("Run in arc's reply opens arc's terminal beside the Thread and runs its line there", async () => {
  const { page, thread, composer, folder } = await onArc()
  const run = await replied(thread, composer, "hostname > ran.txt")
  await run.click()
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  const tile = page.locator("section[data-tile]").filter({ has: screen })
  await expect(tile.locator("header").first()).toContainText("arc")
  await expect
    .poll(() => read(arc!.disk(join(folder, "ran.txt"))))
    .toBe("arc\n")
  // Arc's disk has it, and this machine's folder of that path does not.
  expect(existsSync(join(arc!.code.here, "banda", "ran.txt"))).toBe(false)
  await shot(page, "run-on-arc")
})

test("Run while arc is away says it was not sent and opens no Pane, and nothing runs once arc is back", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, thread, composer, folder } = await onArc()
  const run = await replied(thread, composer, "hostname > late.txt")
  await cut(thread)
  await run.click()
  await expect(page.getByText("arc is away: Run was not sent.")).toBeVisible()
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveCount(0)
  await shot(page, "run-while-away", { toasts: true })

  await back(thread)
  await page.waitForTimeout(1_500)
  await expect(screen).toHaveCount(0)
  expect(existsSync(arc!.disk(join(folder, "late.txt")))).toBe(false)
})

test("a sign-in that runs in a terminal runs in arc's, where a code signs in and the turn goes again, and a way that needs a browser says to sign in on arc", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, thread } = await onArc({ account: true })
  await expect(thread.getByText("needs you to sign in.")).toBeVisible()
  const signIn = thread.getByRole("button", {
    name: "Sign in with Fake account",
  })
  await expect(signIn).toBeVisible()
  await expect(
    thread.getByRole("button", { name: "Sign in with Fake browser" })
  ).toHaveCount(0)
  await expect(
    thread.getByText(
      "Fake AI signs in on a web page in a browser on arc's own computer. Sign in on arc for now."
    )
  ).toBeVisible()

  await signIn.click()
  const terminal = page.getByRole("region", { name: "Sign in: Fake account" })
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await expect(terminal.locator("header").first()).toContainText("arc")
  await shot(page, "sign-in-on-arc")
  await screen.click()
  await page.keyboard.type("fake-code")
  await page.keyboard.press("Enter")
  await expect.poll(() => arc!.signedIn()).toBe(true)
  await expect(thread.getByText(`You said: ${TITLE}`)).toBeVisible()
  await expect(terminal).toBeHidden()
})

test("Codex on arc signs in by the one door, with a device code alone, in the Task, through a reload, and no one is sent to arc", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, thread } = await onArc({ account: "codex" })
  await expect(thread.getByText("needs you to sign in.")).toBeVisible()
  // A way that calls back to arc, its page, would open where no one sees
  // it: its device code alone works from this computer (ADR 0186,
  // decision 1).
  const code = thread.getByRole("button", {
    name: "ChatGPT (device code on another computer)",
  })
  await expect(code).toBeVisible()
  await expect(
    thread.getByRole("button", { name: "Fake browser" })
  ).toHaveCount(0)
  await shot(page, "codex-sign-in-on-arc")

  await code.click()
  const shown = thread.getByText("FAKE-CODE", { exact: true })
  await expect(shown).toBeVisible()
  await expect(thread.getByLabel("Reply to sign-in")).toHaveCount(0)
  await expect(
    thread.getByRole("button", { name: "Open sign-in page · example.invalid" })
  ).toBeVisible()
  await expect(page.getByRole("region", { name: /^Sign in:/ })).toHaveCount(0)
  await shot(page, "codex-device-code-on-arc")
  await thread.getByRole("button", { name: "Hide sign-in code" }).click()
  await expect(shown).toHaveCount(0)
  await expect(
    thread.getByRole("button", { name: "Copy device code" })
  ).toHaveCount(0)
  await thread.getByRole("button", { name: "Show sign-in code" }).click()
  await expect(shown).toBeVisible()
  // The window reloaded while it runs finds it again and watches it on,
  // so the turn still goes again once it ends well.
  await page.reload()
  await expect(shown).toBeVisible()
  // Stand in for the provider confirming the code to the fake CLI.
  const { login } = JSON.parse(
    arc!.banda(
      "call",
      "harnesses.account_status",
      "--params",
      JSON.stringify({ harness: "codex" })
    )
  ).ok.login
  arc!.banda(
    "call",
    "harnesses.login_input",
    "--params",
    JSON.stringify({ login, text: "done\n" })
  )
  await expect(shown).toHaveCount(0)
  await expect.poll(() => arc!.signedIn()).toBe(true)
  await expect(thread.getByText(`You said: ${TITLE}`)).toBeVisible()
})

test("Sign in while arc is away says it was not sent, and opens no terminal", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, thread } = await onArc({ account: true })
  const signIn = thread.getByRole("button", {
    name: "Sign in with Fake account",
  })
  await expect(signIn).toBeVisible()
  await cut(thread)
  await signIn.click()
  await expect(
    thread.getByText("arc is away: Sign in with Fake account was not sent.")
  ).toBeVisible()
  await expect(
    page.getByRole("region", { name: "Sign in: Fake account" })
  ).toHaveCount(0)
})

test("probe5765 recipient", async () => {
  test.setTimeout(300_000)
  const { page, thread, composer, project } = await onArc()
  await page.evaluate(() => {
    const original = globalThis.fetch.bind(globalThis)
    globalThis.fetch = async (input, init) => {
      const result = await original(input, init)
      if (
        init?.method === "PUT" &&
        init.body instanceof Blob &&
        result.status === 204
      ) {
        document.documentElement.dataset.probe5765 = String(init.body.size)
      }
      return result
    }
  })
  const remote = arc!
  const root = join(remote.dir, "data/projects", project, "files")
  for (const size of [60_775_296, 94_433_671]) {
    const name = `probe5765-${size}.mp4`
    const source = join(remote.code.here, name)
    const fd = openSync(source, "wx")
    const buf = Buffer.alloc(65536)
    try {
      for (let at = 0; at < size; at += buf.length) {
        const n = Math.min(buf.length, size - at)
        for (let i = 0; i < n; i++) {
          const pos = at + i
          buf[i] = pos ^ (pos >>> 8) ^ (pos >>> 16) ^ (pos >>> 24)
        }
        expect(writeSync(fd, buf, 0, n)).toBe(n)
      }
    } finally {
      closeSync(fd)
    }
    await composer.fill("cat ")
    await composer.press("End")
    await thread.locator('input[type="file"]').setInputFiles(source)
    await expect(composer.locator("[data-chip=file]")).toContainText(name, {
      timeout: 90000,
    })
    await expect.soft(page.locator("html")).toHaveAttribute(
      "data-probe5765",
      String(size)
    )
    const dest = readdirSync(root)
      .map((d) => join(root, d, name))
      .find((p) => existsSync(p))
    expect(dest).toBeTruthy()
    const { execFileSync } = await import("node:child_process")
    execFileSync("cmp", [source, dest!])
    await composer.press("Enter")
    await expect(
      thread.getByText(`Verified every byte of ${size}`)
    ).toBeVisible({ timeout: 60000 })
    console.log(
      "probe5765 UI remote PUT cmp Fake AI verified",
      size,
      "mount namespace",
      remote.samePath
    )
    if (atDoor()) continue
    const call = (method: string, params: object) =>
      JSON.parse(
        remote.banda(
          "call",
          method,
          "--project",
          project,
          "--params",
          JSON.stringify(params)
        )
      ).ok
    const { token } = call("bytes.upload", { size })
    const response = await fetch(
      `http://127.0.0.1:${remote.ports().from}/u/${token}`,
      {
        method: "PUT",
        body: createReadStream(source),
        duplex: "half",
      } as unknown as RequestInit
    )
    expect(response.status).toBe(204)
    const { path } = call("bytes.keep", { name, bytes: token })
    execFileSync("cmp", [source, path])
    console.log("probe5765 CLI plus HTTP cmp verified", size)
  }
  const listing = (await agentCalls(remote, "probe5765", {})) as unknown as {
    tools: { name: string }[]
  }
  const names = listing.tools.map((t) => t.name)
  expect(names.length).toBeGreaterThan(0)
  expect(
    names.filter((n) => /^(bytes|agents)[._](upload|keep)$/.test(n))
  ).toEqual([])
  console.log("probe5765 MCP tool count", names.length, "no upload or keep")
  const refused = await agentRuns(
    remote,
    "call",
    "bytes.upload",
    "--project",
    project,
    "--params",
    '{"size":60775296}'
  )
  expect(refused.code).not.toBe(0)
  expect(refused.stdout + refused.stderr).toMatch(/window|forbidden|Agent/i)
  console.log("probe5765 Agent CLI refused")
})
