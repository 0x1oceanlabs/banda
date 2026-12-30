/**
 * The driver on a real Chromium: only where `BANDA_CHROMIUM` names a
 * headless shell (`banda browser setup` fetches one). On a system that
 * refuses Chromium's sandbox to that program, `BANDA_CHROMIUM_SANDBOX=off`
 * starts it without, through the library's option for tests: the program
 * itself has none.
 */
import { execFileSync, spawn } from "node:child_process"
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import { createInterface } from "node:readline"
import { PassThrough } from "node:stream"
import { setTimeout as sleep } from "node:timers/promises"
import type {
  Input,
  ReadTab,
  Screenshot,
  SeenTab,
  Shown,
} from "@banda/contract/browser"
import { DRESS } from "@banda/contract/visual"
import { FiltersEngine } from "@ghostery/adblocker"
import { afterAll, afterEach, beforeAll, describe, expect, test } from "vitest"
import { browsers, type Calls, type Kept, type Options } from "./browsers"
import type { Fields } from "./decode"
import { UNPASTED } from "./input"
import { Refusal } from "./refusal"
import type { Watching } from "./watch"
import { serve } from "./lines"

const CHROMIUM = process.env.BANDA_CHROMIUM
const SANDBOX = process.env.BANDA_CHROMIUM_SANDBOX !== "off"

const HOME = `<title>Home</title>
<style>body { margin: 0; background: rgb(200, 0, 0) }
#card { position: fixed; left: 0; top: 300px; width: 600px; height: 200px }</style>
<button onclick="out.textContent = 'Hello'">Greet</button>
<a href="/next">Next</a>
<a href="/popup" target="_blank">Open popup</a>
<a href="/file">Download</a>
<button onclick="out.textContent = 'Said ' + prompt('Name?', 'Roma')">Ask</button>
<form action="/next"><input name="name" aria-label="Name"></form>
<input id="card" type="password" aria-label="Password" value="hunter2secret">
<input aria-label="Card" autocomplete="cc-number" value="4111111111111111">
<select aria-label="Colour"><option>Red</option><option>Blue</option></select>
<p id="out"></p>
<script>
  setTimeout(() => document.body.append("Later"), 400)
  navigator.geolocation.getCurrentPosition(
    () => document.body.append("place given"),
    (error) => document.body.append("place refused " + error.code)
  )
</script>`

/** Reads the picture the test last took back in a page: the colour of a
 * point in the password field, and of one beside it. */
const PIXELS = `<title>Pixels</title><canvas></canvas><script>
  const image = new Image()
  image.onload = () => {
    const canvas = document.querySelector("canvas")
    canvas.width = image.width
    canvas.height = image.height
    const context = canvas.getContext("2d")
    context.drawImage(image, 0, 0)
    const at = (x, y) => [...context.getImageData(x, y, 1, 1).data.slice(0, 3)].join(",")
    document.body.append("field " + at(300, 400) + " beside " + at(1000, 400))
  }
  image.src = "/shot.jpg"
</script>`

/** Says how it is laid out, now and each time that changes; one press
 * of its button moves it on. */
const LAYOUT = `<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Layout</title><p id="out"></p><button onclick="document.title = 'Pressed'; pressed.textContent = 'Pressed it'">Press</button><p id="pressed"></p><a href="/next">Next</a>
<script>
  const coarse = matchMedia("(pointer: coarse)")
  const say = () => out.textContent = "wide " + innerWidth + " high " + innerHeight +
    " ratio " + devicePixelRatio.toFixed(2) + (coarse.matches ? " touch" : " mouse")
  addEventListener("resize", say); coarse.addEventListener("change", say); say()
</script>`

/** A page for the Person's hands: each thing at a place of its own, and
 * what happened said in words. */
const ACT = `<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Act</title>
<style>body { margin: 0; height: 3000px } body > * { position: fixed; left: 0; margin: 0; width: 300px; height: 30px; box-sizing: border-box }</style>
<button style="top: 0" onclick="out.textContent = (event.isTrusted ? 'Clicked' : 'Scripted') + ' with ' + event.button">Go</button>
<input id="name" style="top: 40px" aria-label="Name">
<input id="file" style="top: 80px" type="file" aria-label="File">
<button style="top: 120px" onclick="alert('Stop')">Alert</button>
<p id="out" style="top: 160px"></p>
<p id="moved" style="top: 200px"></p>
<button style="top: 240px" onclick="navigator.clipboard.writeText('git clone arc')">Copy link</button>
<button style="top: 280px" onclick="const t = document.createElement('textarea'); t.value = 'npm i banda'; document.body.append(t); t.select(); document.execCommand('copy'); t.remove()">Copy code</button>
<button style="top: 320px" onclick="document.addEventListener('copy', (e) => { e.clipboardData.setData('text/plain', 'banda up'); e.preventDefault() }, { once: true }); document.execCommand('copy')">Copy command</button>
<button style="top: 360px" onclick="setTimeout(() => navigator.clipboard.writeText('too late'), 1500)">Copy late</button>
<button style="top: 550px" onclick="confirm('Copy?'); navigator.clipboard.writeText('asked first')">Copy asked</button>
<div id="drop" style="top: 400px; height: 60px">Drop here</div>
<textarea id="pasting" style="top: 470px" aria-label="Paste"></textarea>
<p id="composed" style="top: 510px"></p>
<textarea id="lines" style="top: 590px" aria-label="Lines">one line</textarea>
<script>
  const file = document.querySelector("#file")
  file.addEventListener("cancel", () => out.textContent = "No file chosen")
  file.addEventListener("change", () => out.textContent = "Files " + [...file.files].map((one) => one.name + " " + one.size).join(", "))
  drop.addEventListener("dragover", (event) => event.preventDefault())
  drop.addEventListener("drop", (event) => {
    event.preventDefault()
    out.textContent = (event.isTrusted ? "Dropped " : "Scripted ") + [...event.dataTransfer.files].map((one) => one.name + " " + one.size).join(", ") + " at " + event.offsetY
  })
  pasting.addEventListener("paste", (event) => {
    // It reads the files and lets the paste be, as many pages do.
    const files = [...event.clipboardData.files]
    if (!files.length) return
    out.textContent = "Pasted " + files.map((one) => one.name + " " + one.size).join(", ")
  })
  // An editor's: with only a caret it copies or cuts the whole line.
  for (const kind of ["copy", "cut"])
    lines.addEventListener(kind, (event) => {
      event.preventDefault()
      event.clipboardData.setData("text/plain", kind + " " + lines.value)
      if (kind === "copy") return
      lines.value = ""
      // A heavy one is long about it.
      for (const from = Date.now(); Date.now() < from + 1100; );
    })
  addEventListener("scroll", () => moved.textContent = "Scrolled " + (scrollY > 0 ? "down" : "back"))
  addEventListener("touchend", () => moved.textContent = "Touched")
  for (const kind of ["compositionupdate", "compositionend"])
    document.querySelector("#name").addEventListener(kind, (event) => composed.textContent = kind + " " + event.data)
  navigator.clipboard.writeText("unasked")
</script>`

/** A page that takes files as sites do: by a field shown, by a button
 * that opens a hidden one a moment after, and by a field in a frame of
 * another site. */
const uploads = (other: string) => `<title>Uploads</title>
<input id="one" type="file" aria-label="One">
<input id="many" type="file" multiple hidden>
<button onclick="setTimeout(() => many.click(), 300)">Upload</button>
<button onclick="out.textContent = 'Pressed'; window.open('/next')">Nothing</button>
<button onclick="alert('First'); many.click()">Ask</button>
<button onclick="this.count = (this.count ?? 0) + 1; for (const end = Date.now() + 400; Date.now() < end;); busy.textContent = 'Busy ' + this.count; setTimeout(() => many.click(), 400)">Busy</button>
<button onclick="fetch('/pressed'); setTimeout(() => many.click(), 1000)">Slow</button>
<button onclick="one.webkitdirectory = one.multiple = true; one.click()">Turn</button>
<button onclick="many.click(); alert('Told')">Tell</button>
<button onclick="setTimeout(() => { for (const end = Date.now() + 7000; Date.now() < end;); }, 400)">Stuck</button>
<button onclick="many.click(); location = '/next'">Leaves</button>
<button style="position: fixed; left: 100px; top: 500px; width: 100px; height: 40px" onclick="const made = Object.assign(document.createElement('input'), { type: 'file', onchange: () => out.textContent = 'Made ' + made.files[0].name }); document.body.append(made); made.click(); setTimeout(() => made.remove(), 300)">Makes</button>
<input id="whole" type="file" webkitdirectory aria-label="Whole">
<button style="position: fixed; left: 100px; top: 300px; width: 100px; height: 40px" onclick="setTimeout(() => many.click(), 500)">Late</button>
<button onclick="window.open('/picker')">Picks</button>
<button style="position: fixed; left: 100px; top: 400px; width: 100px; height: 40px" onclick="confirm('Replace?'); setTimeout(() => many.click(), 500)">Replace</button>
<input id="sends" type="file" aria-label="Sends" onchange="window.open('/next')">
<p id="cancels"></p>
<p id="busy"></p>
<p id="out"></p>
<iframe src="${other}/framed" title="Framed"></iframe>
<script>
  let count = 0
  for (const field of [one, many]) {
    field.addEventListener("cancel", () => {
      out.textContent = "Cancelled"
      cancels.textContent = "Cancels " + ++count
    })
    field.addEventListener("change", async () => {
      const said = await Promise.all([...field.files].map(async (file) => file.name + " " + await file.text()))
      out.textContent = "Files " + said.join(", ")
    })
  }
</script>`

/** A page of the pointer's shapes, each thing in a row of its own 40
 * pixels high, at its left. */
const SHAPES = `<title>Shapes</title>
<style>body { margin: 0; font: 16px sans-serif } body > :not(script) { display: block; margin: 0; height: 40px; width: 200px; box-sizing: border-box; border: 0 }</style>
<a href="/next">A link</a>
<p>Some words</p>
<input aria-label="Name">
<div style="cursor: wait">Busy</div>
<div style="cursor: url(/shot.jpg), move">Moved</div>
<div style="cursor: none">Hidden</div>
<button>Press</button>
<p style="user-select: none">Not to select</p>
<label>Remember me</label>
<input disabled aria-label="Off">
<div style="cursor: -webkit-grab">Drag</div>
<div id="shadowed"></div>
<iframe srcdoc="<body style='margin: 0'><a href='/next' style='display: block; height: 20px'>In a frame</a>" style="height: 80px; padding: 20px"></iframe>
<div style="height: 2000px"></div>
<script>shadowed.attachShadow({ mode: "open" }).innerHTML = "<p style='margin: 0'>Shadow words</p>"</script>`

/** The size of a JPEG, in its own pixels. */
function sizeOf(jpeg: Buffer) {
  for (let at = 2; at < jpeg.length;) {
    const marker = jpeg[at + 1]!
    if (marker >= 0xc0 && marker <= 0xc3)
      return {
        width: jpeg.readUInt16BE(at + 7),
        height: jpeg.readUInt16BE(at + 5),
      }
    at += 2 + jpeg.readUInt16BE(at + 2)
  }
  throw new Error("No JPEG.")
}

let server: Server
let origin: string
/** The same server as another site, `localhost`. */
let other: string
/** The picture `/shot.jpg` serves. */
let shot = Buffer.alloc(0)
let folder: string
const drivers: Calls[] = []
/** What reached the server of the ads page's ads and of its refusal, and
 * of a press that says itself. */
const asked: string[] = []

/** A driver of its own Chromiums, closed when its test is over. */
const driver = (options: Partial<Options> = {}) => {
  const calls = browsers(
    { chromium: CHROMIUM!, sandbox: SANDBOX, ...options },
    () => {}
  )
  drivers.push(calls)
  return calls
}

/** A profile's folder, and the folder its downloads go to. */
const profile = (name = "p") => ({
  profile: join(folder, name),
  downloads: join(folder, `${name}-downloads`),
  project: `project-${name}`,
})

/** The processes of the Chromium of the profile in `folder`. */
const running = (folder: string) =>
  execFileSync("ps", ["-eww", "-o", "pid=,args="], {
    encoding: "utf8",
    // A machine many work on runs more than the 1 MiB it takes itself.
    maxBuffer: 64 * 1024 * 1024,
  })
    .split("\n")
    .filter((line) => line.includes(`--user-data-dir=${folder}`))

/** Waits until `met`, for 10 s at most. */
const until = async (met: () => boolean | Promise<boolean>) => {
  for (let n = 0; n < 100; n++) {
    if (await met()) return
    await sleep(100)
  }
  throw new Error("It did not come within 10 s.")
}

/** The next answer among the driver's `lines`: a line that says its
 * tabs changed is none. */
const answered = async (lines: AsyncIterator<string>) => {
  for (;;) {
    const { value } = await lines.next()
    const said = JSON.parse(value!) as { id?: number }
    if (said.id !== undefined) return said
  }
}

const by = "agent-1"
const open = (calls: Calls, url = "/", where = profile()) =>
  calls.call("open", { ...where, url: origin + url, by }) as Promise<Shown>
const snapshot = (calls: Calls, tab: number) =>
  calls.call("snapshot", { tab, by }) as Promise<ReadTab>
const act = (calls: Calls, tab: number, what: object) =>
  calls.call("act", { tab, by, ...what }) as Promise<Shown>
/** The ref of the element `named` so in `tree`. */
const refOf = (tree: string, named: string) => {
  const ref = new RegExp(`${named}[^\\n]*\\[ref=(\\w+)\\]`).exec(tree)?.[1]
  if (!ref) throw new Error(`No ${named} in:\n${tree}`)
  return ref
}

describe.skipIf(!CHROMIUM)("the driver, on a real Chromium", () => {
  beforeAll(async () => {
    server = createServer((request, response) => {
      const { pathname } = new URL(request.url!, "http://localhost")
      const html = (body: string) =>
        response.setHeader("content-type", "text/html").end(body)
      if (pathname === "/") return html(HOME)
      if (pathname === "/next") return html("<title>Next</title>Next page")
      if (pathname === "/layout") return html(LAYOUT)
      if (pathname === "/act") return html(ACT)
      if (pathname === "/uploads") return html(uploads(other))
      if (pathname === "/framed")
        return html(
          `<input id="framed" type="file" aria-label="Inner"><p id="out"></p><script>framed.addEventListener("change", () => out.textContent = "Framed " + framed.files[0].name)</script>`
        )
      if (pathname === "/picker")
        return html(
          `<title>Picker</title><input type="file" aria-label="Picked" onchange="window.close()"><button onclick="window.close()">Done</button>`
        )
      if (pathname === "/leaves") {
        const to = new URL(request.url!, origin).searchParams.get("to")
        return html(
          `<title>Leaves</title><input aria-label="Leaves" oninput="this.oninput = null; location = '${to}'"><button onclick="location = '${to}'">Goes</button>`
        )
      }
      if (pathname === "/shapes") return html(SHAPES)
      if (pathname === "/popup") return html("<title>Popup</title>A popup")
      if (pathname === "/titled")
        return html(
          `<title>Titled</title><script>onload = () => setTimeout(() => (document.title = "Retitled"), 2000)</script>`
        )
      if (pathname === "/later")
        return html(
          `<title>Later</title><button id="later" disabled onclick="document.title = 'Clicked'">Later</button><button onclick="document.querySelector('#later').disabled = false">Ready</button>`
        )
      if (pathname === "/link") {
        const to = new URL(request.url!, origin).searchParams.get("to")
        return html(
          `<title>Link</title><a href="${to}">Same</a> <a href="${to}" target="_blank">New</a>
          <button onclick="const one = window.open('${to}gone'); setTimeout(() => one.close(), 5)">Brief</button>
          <button onclick="if (confirm('Go?')) location = '${to}asked'">Ask</button>`
        )
      }
      if (pathname === "/loop")
        return response.writeHead(302, { location: "/loop" }).end()
      if (pathname === "/nothing") return response.writeHead(204).end()
      if (pathname === "/slow")
        return void setTimeout(() => html("<title>Slow</title>"), 600)
      if (pathname === "/pixels") return html(PIXELS)
      if (pathname === "/shot.jpg")
        return response.setHeader("content-type", "image/jpeg").end(shot)
      if (pathname === "/file")
        return response
          .setHeader("content-disposition", 'attachment; filename="report.txt"')
          .end("the report")
      if (pathname === "/cookie")
        return response
          .setHeader("set-cookie", "seen=1; Max-Age=3600; Path=/")
          .end("kept")
      // A page with its icon, and one whose icon is too large to list.
      if (pathname === "/iconed")
        return html(`<title>Iconed</title><link rel="icon" href="/icon.png">`)
      if (pathname === "/icon.png")
        return response.setHeader("content-type", "image/png").end("icon")
      if (pathname === "/heavy")
        return html(`<title>Heavy</title><link rel="icon" href="/heavy.png">`)
      if (pathname === "/both")
        return html(
          `<title>Both</title><link rel="icon" href="/heavy.png"><link rel="icon" href="/icon.png">`
        )
      if (pathname === "/heavy.png")
        return response
          .setHeader("content-type", "image/png")
          .end(Buffer.alloc(17 * 1024))
      // A page of ads and of what is no ad, all of the host `localhost`.
      if (pathname === "/ads") {
        return html(
          `<title>Ads</title><img src="${other}/ad.png"><script src="${other}/ad.js"></script>
          <script src="${other}/stood.js"></script>
          <iframe src="${other}/widget"></iframe>
          <a href="${other}/ad" target="_blank">Opens</a>
          <script>fetch("${other}/refuses", { method: "DELETE" }).then(
            () => document.body.append("was let"),
            () => document.body.append("was refused"))
          fetch("${other}/stood.js", { headers: { "x-a": "1" } }).then(
            () => document.body.append("stand-in fetched"))</script>`
        )
      }
      if (pathname.startsWith("/ad.") || pathname.startsWith("/refuses")) {
        asked.push(`${request.method} ${pathname}`)
        return response.end('document.body.append("ad ran")')
      }
      if (pathname === "/ad") return html("<title>Its own page</title>")
      // A frame that asks for its own host's script, which is no ad there.
      if (pathname === "/widget")
        return html(
          `<title>Widget</title>Widget <script src="/own.js"></script>`
        )
      if (pathname === "/own.js")
        return response.end('document.body.append("widget ran")')
      // A page that says itself in none of its requests, with an ad's frame.
      if (pathname === "/quiet")
        return html(
          `<title>Quiet</title><meta name="referrer" content="no-referrer">
          <iframe src="${other}/ad-frame"
            onload="document.body.append('frame done')"></iframe>`
        )
      if (pathname === "/ad-frame") {
        asked.push(pathname)
        return html("An ad")
      }
      // A page whose service worker passes on what it asks for.
      if (pathname === "/served")
        return html(
          `<title>Served</title>Served <script>
          navigator.serviceWorker.oncontrollerchange = () => {
            const script = document.createElement("script")
            script.src = "${other}/own.js"
            script.onerror = () => document.body.append("was blocked")
            document.body.append(script)
          }
          navigator.serviceWorker.register("/worker.js")</script>`
        )
      if (pathname === "/worker.js")
        return response.setHeader("content-type", "text/javascript").end(
          `onactivate = (event) => event.waitUntil(clients.claim())
          onfetch = (event) => event.respondWith(fetch(event.request))`
        )
      // A page that sends what it made in memory, as an array and as a
      // Blob, and one that asks with as much, and names a button so: each is
      // longer as JSON than a string can be.
      if (pathname === "/sends")
        return html(`<title>Sends</title><body><script>
          const made = new Uint8Array(80 * 1024 * 1024)
          const send = (body) => fetch("/took", { method: "POST", body })
          send(made).then(() => send(new Blob([made])))
            .then(() => document.body.append("sent both"))</script>`)
      if (pathname === "/says")
        return html(`<title>Says</title><body>
          <button onclick="setTimeout(() => prompt('Long?', long()))">Ask</button>
          <button onclick="ariaLabel = long()">Name</button>
          <script>const long = () => "\\xe9".repeat(90e6)</script>`)
      if (pathname === "/junk")
        return html(`<title>Junk</title><body><script>
          for (const junk of ["junk", "null", ""]) __playwright__binding__(junk)
          document.body.append("called it")</script>`)
      if (pathname === "/pressed") {
        asked.push(pathname)
        return response.end()
      }
      if (pathname === "/took")
        return void request.resume().on("end", () => response.end())
      if (pathname === "/whoami")
        return html(`cookie: ${request.headers.cookie ?? "none"}`)
      response.writeHead(404).end()
    })
    await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
    origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`
    other = origin.replace("127.0.0.1", "localhost")
  })
  afterAll(() => void server.close())
  afterEach(async () => {
    await Promise.all(drivers.splice(0).map((calls) => calls.close()))
    rmSync(folder, { recursive: true, force: true })
  })
  // A folder of its own for each test's profiles and downloads.
  const fresh = () =>
    (folder = mkdtempSync(join(tmpdir(), "banda-browser-driver-")))

  /** A driver whose blocker's lists name the ads page's ads. */
  const blocks = () => {
    fresh()
    asked.length = 0
    const engine = FiltersEngine.parse(
      [
        "||localhost^*/ad",
        "||localhost^*/own.js$third-party",
        "||localhost^*/stood.js$redirect=noop.js",
        "||localhost^*/widget",
        "@@||localhost^*/widget$subdocument",
        "||localhost^*/ad-frame$subdocument,third-party",
      ].join("\n")
    )
    engine.updateResources(
      JSON.stringify({
        redirects: [
          {
            name: "noop.js",
            aliases: [],
            body: 'document.body.append("stand-in ran")',
            contentType: "application/javascript",
          },
        ],
        scriptlets: [],
      }),
      "test"
    )
    const lists = join(folder, "blocker.bin")
    writeFileSync(lists, engine.serialize())
    return driver({ lists })
  }
  const adsPage = (calls: Calls, blocker: boolean, page = "/ads") =>
    calls.call("open", {
      ...profile(),
      url: origin + page,
      by,
      blocker,
    }) as Promise<Shown>
  const says = (calls: Calls, tab: number, text: string, seconds?: number) =>
    calls.call("wait_for", { tab, text, by, seconds })

  test("a profile that blocks fails what the lists name and no more, and loads it once it does not", async () => {
    const calls = blocks()
    // Two at once, as the first starts the Chromium: both block.
    const [one, two] = await Promise.all([
      adsPage(calls, true),
      adsPage(calls, true),
    ])
    for (const { tab } of [one, two]) {
      // The site refuses the page's DELETE itself: it is never sent.
      await says(calls, tab, "was refused")
      // The frame's script is its own host's, no third party's.
      const errors: string[] = []
      let tree = ""
      await until(async () => {
        const shown = await snapshot(calls, tab)
        errors.push(...shown.errors)
        return (tree = shown.tree).includes("widget ran")
      })
      expect(tree).toContain("stand-in ran")
      expect(tree).toContain("stand-in fetched")
      expect(tree).not.toContain("ad ran")
      expect(errors.join()).toContain("An ad blocker stopped requests")
      expect(errors.join()).not.toContain("ERR_BLOCKED")
    }
    expect(asked).toEqual(["OPTIONS /refuses", "OPTIONS /refuses"])
    // The same profile, the key turned off: its next tab loads them.
    const shown = await adsPage(calls, false)
    await says(calls, shown.tab, "ad ran")
    expect(asked).toContain("GET /ad.png")
    expect(asked).toContain("GET /ad.js")
  })

  test.each([false, true])(
    "a page that sends more than a string can hold ends no tab, its own nor another (#5375), blocking: %s",
    async (blocker) => {
      const calls = blocks()
      const beside = await adsPage(calls, blocker, "/next")
      const { tab } = await adsPage(calls, blocker, "/sends")
      await says(calls, tab, "sent both", 60)
      expect((await snapshot(calls, beside.tab)).tree).toContain("Next page")
      expect((await snapshot(calls, tab)).tree).toContain("sent both")
    },
    90_000
  )

  test("a page's dialog and a snapshot are answered where no string can hold what they say (#5375)", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls, "/says")
    const { tree } = await snapshot(calls, tab)
    const press = (name: string) =>
      act(calls, tab, { action: "click", ref: refOf(tree, `button "${name}"`) })
    // Chromium takes some seconds to say each.
    await press("Ask")
    const { dialog } = await snapshot(calls, tab)
    expect(dialog).toMatchObject({ message: "Long?", default_prompt: "" })
    await act(calls, tab, { action: "dialog_dismiss", dialog: dialog!.id })
    // What the page is too long to say is refused, once: the call ends.
    await press("Name")
    await expect(snapshot(calls, tab)).rejects.toThrow(
      "The answer is longer than a string can be."
    )
  }, 60_000)

  test("what a page's service worker asks for in its place is judged as the page's", async () => {
    const calls = blocks()
    const { tab } = await adsPage(calls, true, "/served")
    await says(calls, tab, "was blocked")
  })

  test("a page that sends no referrer is the one that asks for its frames", async () => {
    const calls = blocks()
    // A blank tab beside it says nothing of who asks.
    await calls.call("open", { ...profile(), by, blocker: true })
    const { tab } = await adsPage(calls, true, "/quiet")
    await says(calls, tab, "frame done")
    expect(asked).toEqual([])
  })

  test("a page that blocks opens another at an address the lists name, and it loads", async () => {
    const calls = blocks()
    const { tab } = await adsPage(calls, true)
    const { tree } = await snapshot(calls, tab)
    await act(calls, tab, { action: "click", ref: refOf(tree, "Opens") })
    await until(async () => {
      const tabs = (await calls.call("tabs", {
        profile: profile().profile,
      })) as { title: string }[]
      return tabs.some(({ title }) => title === "Its own page")
    })
  })

  test("a tab opens with the first id, is read with refs, and the next id follows", async () => {
    fresh()
    const calls = driver({ firstTab: 7 })
    const home = await open(calls)
    expect(home).toEqual({
      tab: 7,
      url: `${origin}/`,
      title: "Home",
      loading: false,
      moved: false,
      opened: [],
      dialog: null,
      download: null,
      touched: false,
    })
    const read = await snapshot(calls, 7)
    expect(read).toMatchObject({
      url: `${origin}/`,
      title: "Home",
      dialog: null,
    })
    expect(read.tree).toMatch(/button "Greet" \[ref=e\d+\]/)
    // Every permission a site asks for is refused.
    await calls.call("wait_for", { tab: 7, text: "place refused 1", by })
    // A blank tab, with no address.
    const blank = (await calls.call("open", { ...profile(), by })) as Shown
    expect(blank).toMatchObject({ tab: 8, url: "about:blank", title: "" })
    expect(await calls.call("tabs", { profile: profile().profile })).toEqual([
      { id: 7, url: `${origin}/`, title: "Home", driver: null },
      { id: 8, url: "about:blank", title: "", driver: null },
    ])
    expect(await calls.call("where", { tab: 7 })).toEqual({
      url: `${origin}/`,
      profile: profile().profile,
    })
    // Its Chromium is driven over a pipe: no port listens.
    const [browser] = running(profile().profile)
    expect(browser).toContain("--remote-debugging-pipe")
    expect(browser).not.toContain("--remote-debugging-port")
  })

  test("an Agent acts only at the host the engine checked, looked at as its turn comes (#5737)", async () => {
    fresh()
    const calls = driver()
    const away = new URL("/act", origin)
    away.hostname = "away.localhost"
    const from = `/link?to=${encodeURIComponent(away.href)}`
    const { tab } = await open(calls, from)
    const { tree } = await snapshot(calls, tab)
    const went = {
      code: "conflict",
      message: `Tab ${tab} went to another address while Banda checked its site. Take a snapshot and try again.`,
    }
    const press = (checked?: string) =>
      act(calls, tab, { action: "press", key: "Tab", checked })
    await expect(press("away.localhost")).rejects.toMatchObject(went)
    expect((await press("")).url).toBe(origin + from)

    // The page leaves on the click before, which this one waited behind.
    const leaves = act(calls, tab, {
      action: "click",
      ref: refOf(tree, "Same"),
      checked: "",
    })
    const behind = press("")
    expect((await leaves).url).toBe(away.href)
    await expect(behind).rejects.toMatchObject(went)
    expect((await press("away.localhost")).url).toBe(away.href)
    // A caller the engine checked nothing for acts anywhere.
    expect((await press()).url).toBe(away.href)
  })

  test("an act whose page goes before it answers says it was done, which a conflict would not", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls, "/picker")
    const { tree } = await snapshot(calls, tab)
    await expect(
      act(calls, tab, { action: "click", ref: refOf(tree, "Done") })
    ).rejects.toMatchObject({
      code: "may_have_run",
      message: expect.stringMatching(/done.* the page closed\.$/),
    })
  })

  test("a text an Agent types stops where its page leaves the host the engine checked (#5737)", async () => {
    fresh()
    const calls = driver({ opens: 100 })
    const away = new URL("/act", origin)
    away.hostname = "away.localhost"
    const { tab } = await open(
      calls,
      `/leaves?to=${encodeURIComponent(away.href)}`
    )
    const { tree } = await snapshot(calls, tab)
    await expect(
      act(calls, tab, {
        action: "type",
        ref: refOf(tree, "Leaves"),
        text: "x".repeat(20_000),
        checked: "",
      })
    ).rejects.toMatchObject({
      code: "may_have_run",
      message: `It may have been done: tab ${tab} went to another address meanwhile. Take a snapshot.`,
    })
    expect((await snapshot(calls, tab)).url).toBe(away.href)

    // Nor is a file given where the press took the page elsewhere, which
    // was pressed all the same.
    await calls.call("navigate", { tab, to: "back", by })
    const { tree: again } = await snapshot(calls, tab)
    const given = await act(calls, tab, {
      action: "upload",
      ref: refOf(again, "Goes"),
      files: [join(folder, "none.txt")],
      checked: "",
    })
    expect(given).toMatchObject({ url: away.href, no_chooser: true })
  })

  test("the hands click, fill and press, and say where the page went", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls)
    const { tree } = await snapshot(calls, tab)
    const greeted = await act(calls, tab, {
      action: "click",
      ref: refOf(tree, 'button "Greet"'),
    })
    expect(greeted).toMatchObject({ moved: false, url: `${origin}/` })
    expect((await snapshot(calls, tab)).tree).toContain("Hello")
    // Calls on one tab run in the order they came: the snapshot reads
    // what the fill before it typed.
    const name = refOf(tree, 'textbox "Name"')
    const [, filled] = await Promise.all([
      act(calls, tab, { action: "fill", ref: name, text: "Roma" }),
      snapshot(calls, tab),
    ])
    expect(filled.tree).toMatch(/textbox "Name"[^\n]*: Roma/)
    const sent = await act(calls, tab, {
      action: "press",
      ref: name,
      key: "Enter",
    })
    expect(sent).toMatchObject({
      moved: true,
      url: `${origin}/next?name=Roma`,
      title: "Next",
    })
    const back = (await calls.call("navigate", {
      tab,
      to: "back",
      by,
    })) as Shown
    expect(back).toMatchObject({ url: `${origin}/`, title: "Home" })
    const next = await act(calls, tab, {
      action: "click",
      ref: refOf((await snapshot(calls, tab)).tree, 'link "Next"'),
    })
    expect(next).toMatchObject({ moved: true, url: `${origin}/next` })
  })

  test("what is not so is refused in the window's words", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls)
    const { tree } = await snapshot(calls, tab)
    const refused = (work: Promise<unknown>) =>
      work.then(
        () => undefined,
        ({ code, message }: { code?: string; message: string }) => ({
          code,
          message,
        })
      )
    expect(await refused(snapshot(calls, 99))).toEqual({
      code: "not_found",
      message: "There is no tab 99: browser_tabs lists them.",
    })
    expect(
      await refused(calls.call("navigate", { tab, to: "back", by }))
    ).toEqual({
      code: undefined,
      message: `Tab ${tab} has nowhere to go back.`,
    })
    expect(
      await refused(act(calls, tab, { action: "click", ref: "e999" }))
    ).toEqual({
      code: undefined,
      message: "e999 is not on the page now: take a new snapshot.",
    })
    expect(
      await refused(
        act(calls, tab, {
          action: "select",
          ref: refOf(tree, 'combobox "Colour"'),
          values: ["Green"],
        })
      )
    ).toEqual({
      code: "invalid",
      message: `${refOf(tree, 'combobox "Colour"')} has no option "Green". Its options: "Red", "Blue".`,
    })
    expect(
      await refused(act(calls, tab, { action: "press", key: "Ctrl+A" }))
    ).toMatchObject({ code: "invalid" })
    expect(
      await refused(
        calls.call("navigate", { tab, to: "file:///etc/passwd", by })
      )
    ).toMatchObject({ code: "invalid" })
    expect(
      await refused(
        calls.call("wait_for", { tab, text: "Never there", seconds: 1, by })
      )
    ).toEqual({
      code: undefined,
      message: `Tab ${tab} did not show "Never there" within 1 s.`,
    })
    expect(await refused(calls.call("fly", {}))).toMatchObject({
      code: "invalid",
    })
    // An address that does not answer leaves no tab behind.
    expect(
      await refused(
        calls.call("open", { ...profile(), url: "http://127.0.0.1:1/", by })
      )
    ).toMatchObject({ code: undefined })
    expect(
      await calls.call("tabs", { profile: profile().profile })
    ).toHaveLength(1)
  })

  test("a prompt is held for an answer, and accepted with text", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls)
    const { tree } = await snapshot(calls, tab)
    const asked = await act(calls, tab, {
      action: "click",
      ref: refOf(tree, 'button "Ask"'),
    })
    expect(asked.dialog).toMatchObject({
      kind: "prompt",
      message: "Name?",
      default_prompt: "Roma",
      url: `${origin}/`,
    })
    const dialog = asked.dialog!.id
    // While it is open, a snapshot answers the dialog, and the hands wait.
    expect(await snapshot(calls, tab)).toEqual({
      url: `${origin}/`,
      title: "Home",
      tree: "",
      errors: [],
      dialog: asked.dialog,
    })
    await expect(
      act(calls, tab, { action: "click", ref: refOf(tree, 'button "Greet"') })
    ).rejects.toThrow(
      `The page waits for dialog ${dialog}. Take a snapshot and answer it first.`
    )
    await expect(calls.call("screenshot", { tab, by })).rejects.toThrow(
      "The page has an open dialog. Answer it before taking a screenshot."
    )
    await expect(
      act(calls, tab, { action: "dialog_dismiss", dialog, text: "Ada" })
    ).rejects.toThrow("Only accepting a prompt takes text.")
    const answered = await act(calls, tab, {
      action: "dialog_accept",
      dialog,
      text: "Ada",
    })
    expect(answered).toMatchObject({ moved: true, dialog: null, title: "Home" })
    expect((await snapshot(calls, tab)).tree).toContain("Said Ada")
    await expect(
      act(calls, tab, { action: "dialog_accept", dialog })
    ).rejects.toThrow("That page dialog is no longer open.")
  })

  test("a password and a card are hidden in the tree, black in the picture, and the Person's to fill", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls)
    const { tree } = await snapshot(calls, tab)
    expect(tree).not.toContain("hunter2secret")
    expect(tree).not.toContain("4111111111111111")
    expect(tree).toMatch(/textbox "Password"[^\n]*: ••••/)
    await expect(
      act(calls, tab, {
        action: "fill",
        ref: refOf(tree, 'textbox "Password"'),
        text: "x",
      })
    ).rejects.toMatchObject({ code: "forbidden" })
    const picture = (await calls.call("screenshot", { tab, by })) as Screenshot
    expect(picture).toMatchObject({
      tab,
      url: `${origin}/`,
      title: "Home",
      width: 1280,
      height: 800,
    })
    expect(picture.pictures).toHaveLength(1)
    expect(picture.pictures[0].mime).toBe("image/jpeg")
    shot = Buffer.from(picture.pictures[0].data, "base64")
    expect(shot.length).toBeLessThanOrEqual(1024 * 1024)
    // The picture, read back in a page: the field is black, the page
    // beside it red.
    const pixels = await open(calls, "/pixels")
    await calls.call("wait_for", { tab: pixels.tab, text: "field ", by })
    const said = /field (\d+),(\d+),(\d+) beside (\d+),(\d+),(\d+)/.exec(
      (await snapshot(calls, pixels.tab)).tree
    )!
    const [fr, fg, fb, br, bg, bb] = said.slice(1).map(Number)
    expect(Math.max(fr, fg, fb)).toBeLessThan(40)
    expect(br).toBeGreaterThan(150)
    expect(Math.max(bg, bb)).toBeLessThan(60)
  })

  test("a download lands in the folder, under a name no file there has", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls)
    const link = refOf((await snapshot(calls, tab)).tree, 'link "Download"')
    const { downloads } = profile()
    const first = await act(calls, tab, { action: "click", ref: link })
    expect(first.download).toBe(join(downloads, "report.txt"))
    const second = await act(calls, tab, { action: "click", ref: link })
    expect(second.download).toBe(join(downloads, "report (1).txt"))
    for (const path of [first.download!, second.download!])
      await until(() => readFileSync(path, "utf8") === "the report")
  })

  test("a page a click opens is a tab with the next id", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls)
    const clicked = await act(calls, tab, {
      action: "click",
      ref: refOf((await snapshot(calls, tab)).tree, 'link "Open popup"'),
    })
    expect(clicked.opened).toEqual([
      {
        id: tab + 1,
        url: `${origin}/popup`,
        title: expect.any(String),
        driven: false,
        lent: false,
        place: "machine",
      },
    ])
    expect((await snapshot(calls, tab + 1)).tree).toContain("A popup")
    expect(await calls.call("close", { tab: tab + 1 })).toBeNull()
    await expect(snapshot(calls, tab + 1)).rejects.toMatchObject({
      code: "not_found",
    })
  })

  test("it waits for a text, a ref and an address", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls)
    const later = (await calls.call("wait_for", {
      tab,
      text: "Later",
      by,
    })) as Shown
    expect(later).toMatchObject({ tab, url: `${origin}/`, dialog: null })
    const { tree } = await snapshot(calls, tab)
    const link = refOf(tree, 'link "Next"')
    await calls.call("wait_for", { tab, ref: link, by })
    const [, there] = await Promise.all([
      act(calls, tab, { action: "click", ref: link }),
      calls.call("wait_for", { tab, url: "/next", by }) as Promise<Shown>,
    ])
    expect(there.url).toBe(`${origin}/next`)
  })

  test("two profiles share nothing, and a profile is kept across the driver's restart", async () => {
    fresh()
    const one = profile("one")
    const two = profile("two")
    const calls = driver()
    await open(calls, "/cookie", one)
    const mine = await open(calls, "/whoami", one)
    expect((await snapshot(calls, mine.tab)).tree).toContain("cookie: seen=1")
    const theirs = await open(calls, "/whoami", two)
    expect((await snapshot(calls, theirs.tab)).tree).toContain("cookie: none")
    expect(running(one.profile).length).toBeGreaterThan(0)
    expect(running(two.profile).length).toBeGreaterThan(0)
    await calls.close()
    expect(running(one.profile)).toEqual([])
    const again = driver()
    const still = await open(again, "/whoami", one)
    expect((await snapshot(again, still.tab)).tree).toContain("cookie: seen=1")
  })

  test("a profile's Chromium quits a while after its last tab closed, and not before", async () => {
    fresh()
    const calls = driver({ idle: 1500 })
    const where = profile()
    const first = await open(calls, "/", where)
    const second = await open(calls, "/next", where)
    await calls.call("close", { tab: first.tab })
    await calls.call("close", { tab: second.tab })
    expect(await calls.call("tabs", { profile: where.profile })).toEqual([])
    // A tab opened meanwhile keeps it: the same Chromium goes on.
    const pids = running(where.profile)
    expect(pids.length).toBeGreaterThan(0)
    await sleep(700)
    const third = await open(calls, "/", where)
    await sleep(1200)
    expect(running(where.profile)).toEqual(pids)
    await calls.call("close", { tab: third.tab })
    await sleep(700)
    expect(running(where.profile)).toEqual(pids)
    await until(() => running(where.profile).length === 0)
    expect(await calls.call("tabs", { profile: where.profile })).toEqual([])
    // And it starts again for the next tab.
    const fourth = await open(calls, "/", where)
    expect(fourth).toMatchObject({ tab: third.tab + 1, title: "Home" })
  }, 30_000)

  test("its input closing ends it, with no Chromium left", async () => {
    fresh()
    const input = new PassThrough()
    const output = new PassThrough()
    const answers = createInterface({ input: output })[Symbol.asyncIterator]()
    const where = profile()
    const served = serve(
      input,
      output,
      browsers({ chromium: CHROMIUM!, sandbox: SANDBOX }, () => {}),
      () => {}
    )
    input.write(
      `${JSON.stringify({ id: 1, method: "open", params: { ...where, url: `${origin}/`, by } })}\n`
    )
    expect(await answered(answers)).toMatchObject({
      id: 1,
      ok: { tab: 1, title: "Home" },
    })
    expect(running(where.profile).length).toBeGreaterThan(0)
    input.end()
    await served
    expect(running(where.profile)).toEqual([])
  })

  test("a popup whose page closes it says the tab that opened it, and one closed for it does not (#5432)", async () => {
    fresh()
    const calls = driver()
    const kept: Kept[] = []
    calls.keeps((line) => void kept.push(line))
    const { tab } = await open(calls, "/uploads")
    const { tree: read } = await snapshot(calls, tab)
    const picks = async () => {
      const before = kept.length
      await act(calls, tab, {
        action: "click",
        ref: refOf(read, 'button "Picks"'),
      })
      await until(() => kept.length > before)
      return (kept.at(-1) as { opened: number }).opened
    }
    const itself = await picks()
    const { tree: shown } = await snapshot(calls, itself)
    const ref = refOf(shown, 'button "Done"')
    // Its tab may be gone as the click answers.
    await act(calls, itself, { action: "click", ref }).catch(() => {})
    await until(() => "closed" in kept.at(-1)!)
    expect(kept.at(-1)).toEqual({ closed: itself, opener: tab })
    const closed = await picks()
    await calls.call("close", { tab: closed })
    expect(kept.at(-1)).toEqual({ closed })
  }, 30_000)

  test("it says its tabs changed as one opens, takes a step, goes elsewhere and closes, and seldom; and which opened and closed, at once (#2023)", async () => {
    fresh()
    const calls = driver()
    /** When it said so, each time. */
    const said: number[] = []
    /** Which tabs opened and closed, in order. */
    const kept: Kept[] = []
    calls.follows(() => void said.push(Date.now()))
    calls.keeps((line) => void kept.push(line))
    /** How often it said so, once it says no more. */
    const settled = async () => {
      await sleep(300)
      return said.length
    }
    const where = profile()
    const agent = { by: "agent-7", agent: true }
    const list = () => calls.call("tabs", { profile: where.profile })
    const opened = (await calls.call("open", {
      ...where,
      url: `${origin}/next`,
      ...agent,
    })) as Shown
    const { tab } = opened
    // Said before the answer that names it.
    expect(kept).toEqual([{ opened: tab, project: where.project }])
    await until(() => said.length > 0)
    const step = `Opening 127.0.0.1:${new URL(origin).port}`
    await until(async () => {
      const [first] = (await list()) as { title: string }[]
      return first?.title === "Next"
    })
    // The list says who drives it, and its step, and not where its
    // hands went; and that the Agent is in it now (#4257).
    expect(await list()).toEqual([
      {
        id: tab,
        url: `${origin}/next`,
        title: "Next",
        driver: { agent: "agent-7", step },
        here: true,
      },
    ])
    // Its next step is one change.
    let before = await settled()
    await calls.call("snapshot", { tab, ...agent })
    await until(() => said.length > before)
    expect(await list()).toMatchObject([
      { driver: { agent: "agent-7", step: "Reading the page" } },
    ])
    // The same step again is none, nor is the Person's own call.
    before = await settled()
    await calls.call("snapshot", { tab, ...agent })
    await snapshot(calls, tab)
    expect(await settled()).toBe(before)
    // The Person takes it elsewhere: no step, and the page went.
    await calls.call("navigate", { tab, to: `${origin}/`, by })
    await until(() => said.length > before)
    await until(async () => {
      const [first] = (await list()) as { title: string }[]
      return first?.title === "Home"
    })
    // Many changes at once are said in a few lines.
    before = await settled()
    await Promise.all([
      open(calls, "/next", where),
      open(calls, "/next", where),
      open(calls, "/next", where),
    ])
    const burst = (await settled()) - before
    expect(burst).toBeGreaterThan(0)
    const here = async () =>
      ((await list()) as { id: number; here?: true }[])
        .filter((one) => one.here)
        .map((one) => one.id)
    expect((await list()) as unknown[]).toHaveLength(4)
    // The Agent is in its tab still: the Person's calls move it not.
    expect(await here()).toEqual([tab])
    // A tab that closes is a change, and says it closed before its
    // close answers.
    expect(kept).toHaveLength(4)
    before = said.length
    await calls.call("close", { tab })
    expect(kept.at(-1)).toEqual({ closed: tab })
    await until(() => said.length > before)
    expect((await list()) as unknown[]).toHaveLength(3)
    expect(await here()).toEqual([])
    // Never sooner than 100 ms after the last time.
    const apart = said.slice(1).map((at, n) => at - said[n]!)
    expect(Math.min(...apart)).toBeGreaterThanOrEqual(95)
  })

  test("a title a page sets after it loaded is a change of its tabs (#4238)", async () => {
    fresh()
    const calls = driver()
    /** When it said its tabs changed, each time. */
    const said: number[] = []
    calls.follows(() => void said.push(Date.now()))
    const where = profile()
    const title = async () => {
      const [first] = (await calls.call("tabs", {
        profile: where.profile,
      })) as { title: string }[]
      return first?.title
    }
    await open(calls, "/titled", where)
    await until(async () => (await title()) === "Titled")
    // The page retitles itself 2 s after it loaded, long after what its
    // load changed was said; it is said after it too.
    await until(async () => (await title()) === "Retitled")
    const retitled = Date.now() - 150
    await until(() => said.some((at) => at >= retitled))
  }, 30_000)

  test("a tab keeps its page's title in the list while it goes to a slow page of another site (#5601)", async () => {
    fresh()
    const calls = driver()
    const where = profile()
    const { tab } = await open(calls, "/", where)
    const listed = async () => {
      const [first] = (await calls.call("tabs", {
        profile: where.profile,
      })) as { url: string; title: string }[]
      return first
    }
    const home = { url: `${origin}/`, title: "Home" }
    const goes = calls.call("navigate", { tab, to: `${other}/slow`, by })
    let there = false
    const gone = goes.then(() => (there = true))
    let looks = 0
    for (; !there; looks++) {
      const now = await listed()
      if (now?.url === home.url) expect(now).toMatchObject(home)
    }
    await gone
    expect(looks).toBeGreaterThan(5)
    expect(await listed()).toMatchObject({
      url: `${other}/slow`,
      title: "Slow",
    })
  })

  test("a page's icon is listed as a data: image, once its page loaded: the first it names that is not too large; none where it has none (#4343)", async () => {
    fresh()
    const calls = driver()
    const where = profile()
    const icons = async (icons = true) =>
      Object.fromEntries(
        (
          (await calls.call("tabs", { profile: where.profile, icons })) as {
            title: string
            icon?: string
          }[]
        ).map(({ title, icon }) => [title, icon])
      )
    await open(calls, "/heavy", where)
    await open(calls, "/next", where)
    await open(calls, "/both", where)
    await open(calls, "/iconed", where)
    await until(async () => (await icons())["Iconed"] !== undefined)
    await sleep(500)
    const icon = `data:image/png;base64,${Buffer.from("icon").toString("base64")}`
    expect(await icons()).toEqual({
      Heavy: undefined,
      Next: undefined,
      Both: icon,
      Iconed: icon,
    })
    // A list that asks for none, an Agent's, says none.
    expect(Object.values(await icons(false))).toEqual([
      undefined,
      undefined,
      undefined,
      undefined,
    ])
  }, 30_000)

  /** What the watches of `calls` are told, and the frames each got. */
  const watches = (calls: Calls) => {
    const told: [number, Watching][] = []
    calls.hears((watch, event) => void told.push([watch, event]))
    const of = (watch: number) =>
      told.flatMap(([to, event]) => (to === watch ? [event] : []))
    const frames = (watch: number) =>
      of(watch).filter((event) => event.kind === "frame")
    const tabs = new Map<number, number>()
    return {
      of,
      frames,
      /** The watch `watch` of `tab` begins, for a Pane of `viewer`. */
      watch: (tab: number, watch: number, viewer: object = {}) => {
        tabs.set(watch, tab)
        return calls.call("watch", {
          tab,
          watch,
          width: 1280,
          height: 800,
          scale: 1,
          phone: false,
          ...viewer,
        })
      },
      /** Acks the last frame `watch` got, of the tab it watches. */
      ack: (watch: number) =>
        calls.call("watched", {
          tab: tabs.get(watch),
          watch,
          frame: frames(watch).at(-1)!.frame,
        }),
      /** The last state `watch` was told. */
      state: (watch: number) =>
        of(watch).findLast((event) => event.kind === "state"),
    }
  }
  /** Waits until the layout page in `tab` says it is laid out as
   * `said`. */
  const laidOut = async (calls: Calls, tab: number, said: string) => {
    let now: string | undefined
    const read = async () =>
      (now = /wide \d+ high \d+ ratio [\d.]+ \w+/.exec(
        (await snapshot(calls, tab)).tree
      )?.[0])
    await until(async () => (await read()) === said).catch(() => {})
    expect(now).toBe(said)
  }

  test("a watcher gets a still page's picture at once, and a change's only once it acked", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/layout")
    await seen.watch(tab, 1)
    await until(() => seen.frames(1).length === 1)
    expect(seen.of(1).slice(0, 2)).toEqual([
      // A tab opened at an address has no history either way (#3479).
      {
        kind: "page",
        url: `${origin}/layout`,
        title: "Layout",
        back: false,
        forward: false,
      },
      // Its tab was opened with no word of an Agent.
      { kind: "state", driver: null },
    ])
    const [first] = seen.frames(1)
    expect(first).toMatchObject({ frame: 1, width: 1280, height: 800 })
    expect(sizeOf(Buffer.from(first!.data, "base64"))).toEqual({
      width: 1280,
      height: 800,
    })
    // The page changes, and no frame comes before the ack.
    const { tree } = await snapshot(calls, tab)
    await act(calls, tab, {
      action: "click",
      ref: refOf(tree, 'button "Press"'),
    })
    await sleep(500)
    expect(seen.frames(1)).toHaveLength(1)
    await seen.ack(1)
    await until(() => seen.frames(1).length === 2)
    expect(seen.frames(1)[1]!.data).not.toBe(first!.data)
    // A page that is still sends nothing more, and its new title is told.
    await seen.ack(1)
    await sleep(700)
    expect(seen.frames(1)).toHaveLength(2)
    expect(seen.of(1)).toContainEqual({
      kind: "page",
      url: `${origin}/layout`,
      title: "Pressed",
      back: false,
      forward: false,
    })
  })

  /** A port of this machine nobody listens on, and what listens there. */
  const deadPort = async () => {
    const late = createServer((_, response) =>
      response
        .setHeader("content-type", "text/html")
        .end("<title>Up</title>Here now")
    )
    const listen = (port: number) =>
      new Promise<void>((done) => late.listen(port, "127.0.0.1", done))
    await listen(0)
    const { port } = late.address() as AddressInfo
    await new Promise((done) => late.close(done))
    return { port, late, up: () => listen(port) }
  }

  test("an address that does not open: the watch, the list, a call's answer and a snapshot say why, and keep the address; Reload opens it once it is there (#2023)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { port, late, up } = await deadPort()
    const dead = `http://127.0.0.1:${port}/app#/settings`
    const { tab } = await open(calls, "/next")
    await seen.watch(tab, 1)
    const place = () =>
      seen.of(1).findLast((event) => event.kind === "page") as
        Extract<Watching, { kind: "page" }> | undefined
    const go = (to: string) =>
      calls.call("navigate", { tab, to, by }) as Promise<Shown>

    expect(await go(dead)).toMatchObject({
      url: dead,
      failed: "ERR_CONNECTION_REFUSED",
    })
    await until(() => place()?.failed === "ERR_CONNECTION_REFUSED")
    await until(() => place()?.back === true)
    expect(place()).toMatchObject({ url: dead, forward: false })
    // The list of the tabs keeps the address too.
    expect(await calls.call("tabs", { profile: profile().profile })).toEqual([
      expect.objectContaining({ id: tab, url: dead }),
    ])
    // One who comes to watch later hears it as well.
    await seen.watch(tab, 2)
    await until(() => seen.of(2).length > 0)
    expect(seen.of(2)[0]).toMatchObject({
      kind: "page",
      url: dead,
      failed: "ERR_CONNECTION_REFUSED",
    })

    expect(await go("reload")).toMatchObject({
      url: dead,
      failed: "ERR_CONNECTION_REFUSED",
    })
    // A tab opened there is none, and its opener hears why.
    await expect(
      calls.call("open", { ...profile(), url: dead, by })
    ).rejects.toThrow("The address did not open: ERR_CONNECTION_REFUSED.")
    // An Agent's is none either, and the Agent is in the tab it was in
    // still (#4257).
    const agent = { by: "agent-7", agent: true }
    await calls.call("snapshot", { tab, ...agent })
    await expect(
      calls.call("open", { ...profile(), url: dead, ...agent })
    ).rejects.toThrow("The address did not open: ERR_CONNECTION_REFUSED.")
    const listed = (await calls.call("tabs", {
      profile: profile().profile,
    })) as {
      id: number
      here?: true
    }[]
    expect(listed.find((one) => one.id === tab)).toMatchObject({ here: true })
    // What leaves the page as it was is refused: the page says nothing of
    // it.
    await expect(go(`${origin}/nothing`)).rejects.toThrow(
      "The address did not open: ERR_ABORTED."
    )

    // An Agent that reads it hears why it is empty.
    expect(await snapshot(calls, tab)).toMatchObject({
      url: dead,
      failed: "ERR_CONNECTION_REFUSED",
    })

    await up()
    expect((await go("reload")).failed).toBeUndefined()
    await until(() => !place()?.failed)
    expect(place()).toMatchObject({ url: dead })
    late.closeAllConnections()
    late.close()

    // Its other names come as Chromium has them.
    expect(await go("http://gihtub.invalid/")).toMatchObject({
      url: "http://gihtub.invalid/",
      failed: "ERR_NAME_NOT_RESOLVED",
    })
    expect(await go(`${origin}/loop`)).toMatchObject({
      failed: "ERR_TOO_MANY_REDIRECTS",
    })
    // While the next address still loads, nothing is said of it.
    const from = seen.of(1).length
    expect((await go(`${origin}/slow`)).failed).toBeUndefined()
    await until(() => place()?.url === `${origin}/slow`)
    for (const event of seen.of(1).slice(from))
      if (event.kind === "page" && event.url.endsWith("/slow"))
        expect(event.failed).toBeUndefined()
    // Back to a page that opens, nothing of it is left.
    expect((await go(`${origin}/next`)).failed).toBeUndefined()
    await until(() => place()?.url === `${origin}/next`)
    expect(place()?.failed).toBeUndefined()
  }, 30_000)

  test("a link whose page does not open says why, in its tab and in a new one (#2023)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { port } = await deadPort()
    const dead = `http://127.0.0.1:${port}/`
    const { tab } = await open(calls, `/link?to=${encodeURIComponent(dead)}`)
    await seen.watch(tab, 1)
    const { tree } = await snapshot(calls, tab)
    const click = (named: string) =>
      act(calls, tab, { action: "click", ref: refOf(tree, named) })
    // One closed before it showed leaves nothing to the next.
    await click('button "Brief"')
    const { opened } = await click('link "New"')
    expect(opened).toEqual([expect.objectContaining({ url: dead })])
    await seen.watch(opened[0]!.id, 2)
    await until(() => seen.of(2).length > 0)
    expect(seen.of(2)[0]).toMatchObject({
      url: dead,
      failed: "ERR_CONNECTION_REFUSED",
    })
    const asking = await click('button "Ask"')
    expect(
      await act(calls, tab, {
        action: "dialog_accept",
        dialog: asking.dialog!.id,
      })
    ).toMatchObject({ url: `${dead}asked`, failed: "ERR_CONNECTION_REFUSED" })
    await calls.call("navigate", { tab, to: "back", by })
    const again = await snapshot(calls, tab)
    expect(
      await act(calls, tab, {
        action: "click",
        ref: refOf(again.tree, 'link "Same"'),
      })
    ).toMatchObject({
      moved: true,
      url: dead,
      failed: "ERR_CONNECTION_REFUSED",
    })
    await until(() =>
      seen.of(1).some((event) => event.kind === "page" && !!event.failed)
    )
  })

  test("two watch one tab: each gets the picture, and the slow one holds up no other", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/layout")
    await seen.watch(tab, 1)
    await until(() => seen.frames(1).length === 1)
    await seen.watch(tab, 2)
    await until(() => seen.frames(2).length === 1)
    await seen.ack(1)
    const { tree } = await snapshot(calls, tab)
    await act(calls, tab, {
      action: "click",
      ref: refOf(tree, 'button "Press"'),
    })
    await until(() => seen.frames(1).length === 2)
    await seen.ack(1)
    await sleep(300)
    // The one that never acked got no more, and gets the latest once it does.
    expect(seen.frames(2)).toHaveLength(1)
    await seen.ack(2)
    await until(() => seen.frames(2).length === 2)
    expect(seen.frames(2)[1]!.frame).toBe(seen.frames(1).at(-1)!.frame)
    // One goes: the other still watches. Both gone, a new one starts anew.
    await calls.call("unwatch", { watch: 1 })
    await calls.call("unwatch", { watch: 2 })
    await calls.call("unwatch", { watch: 2 })
    await seen.watch(tab, 3)
    await until(() => seen.frames(3).length === 1)
    expect(seen.frames(3)[0]!.frame).toBe(1)
  })

  test("a phone's watch lays the page out as a phone does, across its navigations, until another watcher comes", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/layout")
    await laidOut(calls, tab, "wide 1280 high 800 ratio 1.00 mouse")
    const phone = { width: 390, height: 844, scale: 3, phone: true }
    await seen.watch(tab, 1, phone)
    // Its scale is what its sharp picture shows: 1920 pixels long.
    await laidOut(calls, tab, "wide 390 high 844 ratio 2.27 touch")
    // A moving frame is the page's CSS pixels; the still page's is sharp,
    // and the last.
    const pixels = () =>
      sizeOf(Buffer.from(seen.frames(1).at(-1)!.data, "base64"))
    await until(() => seen.frames(1).length === 1)
    expect(seen.frames(1)[0]).toMatchObject({ width: 390, height: 844 })
    expect(pixels()).toEqual({ width: 390, height: 844 })
    let acked = 0
    await until(async () => {
      if (seen.frames(1).length > acked) {
        acked = seen.frames(1).length
        await seen.ack(1)
      }
      return pixels().height === 1920
    })
    expect(seen.frames(1).at(-1)).toMatchObject({ width: 390, height: 844 })
    expect(pixels()).toEqual({ width: 887, height: 1920 })
    await sleep(700)
    expect(seen.frames(1)).toHaveLength(acked)
    // The hands act in it, and an Agent's picture is the page's size.
    const { tree } = await snapshot(calls, tab)
    await act(calls, tab, {
      action: "click",
      ref: refOf(tree, 'button "Press"'),
    })
    expect((await snapshot(calls, tab)).tree).toContain("Pressed it")
    const shot = (await calls.call("screenshot", { tab, by })) as Screenshot
    expect(shot).toMatchObject({ width: 390, height: 844 })
    expect(sizeOf(Buffer.from(shot.pictures[0]!.data, "base64"))).toEqual({
      width: 390,
      height: 844,
    })
    // Another document, and another site's: the layout holds.
    await calls.call("navigate", { tab, to: `${origin}/next`, by })
    await calls.call("navigate", {
      tab,
      to: `${other}/layout`,
      by,
    })
    await laidOut(calls, tab, "wide 390 high 844 ratio 2.27 touch")
    // It stays when the phone goes, and with no watcher at all.
    await calls.call("unwatch", { watch: 1 })
    await calls.call("navigate", { tab, to: "reload", by })
    await laidOut(calls, tab, "wide 390 high 844 ratio 2.27 touch")
    // The Pane shown last sets it.
    await seen.watch(tab, 2, phone)
    await seen.watch(tab, 3, { width: 1000, height: 700 })
    await laidOut(calls, tab, "wide 1000 high 700 ratio 1.00 mouse")
  }, 30_000)

  test("a watcher that goes leaves the page to the last of those who still watch, and the last one leaves it as it is", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/layout")
    const desk = { width: 1000, height: 700 }
    const wide = { width: 1200, height: 600 }
    const phone = { width: 390, height: 844, scale: 3, phone: true }
    const DESK = "wide 1000 high 700 ratio 1.00 mouse"
    const PHONE = "wide 390 high 844 ratio 2.27 touch"
    /** Acks each frame `watch` gets until one is `size`. */
    const pictured = (watch: number, size: object) => {
      let acked = 0
      return until(async () => {
        const got = seen.frames(watch)
        if (got.length === acked) return false
        acked = got.length
        await seen.ack(watch)
        const { width, height } = got.at(-1)!
        return expect.objectContaining(size).asymmetricMatch({ width, height })
      })
    }
    // A desktop's Pane watches, a phone comes and goes: the page is the
    // desktop's again, and so is its picture, with no new watch.
    await seen.watch(tab, 1, desk)
    await pictured(1, desk)
    await seen.watch(tab, 2, phone)
    await laidOut(calls, tab, PHONE)
    await pictured(1, { width: 390, height: 844 })
    await calls.call("unwatch", { watch: 2 })
    await laidOut(calls, tab, DESK)
    await pictured(1, desk)
    // One that did not set the layout goes: nothing changes.
    await seen.watch(tab, 3, wide)
    await seen.watch(tab, 4, phone)
    await calls.call("unwatch", { watch: 3 })
    await laidOut(calls, tab, PHONE)
    // The last of those who remain is not the first: 5, not 1.
    await seen.watch(tab, 5, wide)
    await seen.watch(tab, 6, phone)
    await calls.call("unwatch", { watch: 6 })
    await laidOut(calls, tab, "wide 1200 high 600 ratio 1.00 mouse")
    await calls.call("unwatch", { watch: 5 })
    await laidOut(calls, tab, PHONE)
    await calls.call("unwatch", { watch: 4 })
    await laidOut(calls, tab, DESK)
    // The last watcher goes: the page stays, and a new watch of the
    // size it had before the phone lays it out for itself.
    await seen.watch(tab, 7, phone)
    await calls.call("unwatch", { watch: 1 })
    await calls.call("unwatch", { watch: 7 })
    await calls.call("navigate", { tab, to: "reload", by })
    await laidOut(calls, tab, PHONE)
    await seen.watch(tab, 8, desk)
    await laidOut(calls, tab, DESK)
    await pictured(8, desk)
  }, 60_000)

  test("a watcher sees who drives the tab, its step and where its hands go, and the tab closing", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const agent = { by: "agent-7", agent: true }
    const opened = (await calls.call("open", {
      ...profile(),
      url: `${origin}/layout`,
      ...agent,
    })) as Shown
    const { tab } = opened
    await seen.watch(tab, 1)
    expect(seen.state(1)).toEqual({
      kind: "state",
      driver: {
        agent: "agent-7",
        step: "Opening 127.0.0.1:" + new URL(origin).port,
      },
    })
    const read = (await calls.call("snapshot", { tab, ...agent })) as ReadTab
    expect(seen.state(1)).toMatchObject({
      driver: { step: "Reading the page" },
    })
    // Its hands wait for the cursor to go where they act.
    const began = Date.now()
    await calls.call("act", {
      tab,
      action: "click",
      ref: refOf(read.tree, 'button "Press"'),
      ...agent,
    })
    expect(Date.now() - began).toBeGreaterThanOrEqual(300)
    const state = seen.state(1) as Extract<Watching, { kind: "state" }>
    expect(state.driver).toMatchObject({
      agent: "agent-7",
      step: 'Clicking "Press"',
    })
    const at = state.driver!.at!
    expect(at.x).toBeGreaterThan(0)
    expect(at.x).toBeLessThan(200)
    expect(at.y).toBeGreaterThan(0)
    // The Person's own call shows no one driving anew.
    await snapshot(calls, tab)
    expect(seen.state(1)).toBe(state)
    await calls.call("navigate", { tab, to: `${origin}/next`, ...agent })
    // The watch says where the tab's history goes from there (#3479).
    const next = {
      kind: "page",
      url: `${origin}/next`,
      title: "Next",
      back: true,
      forward: false,
    }
    await until(() =>
      seen
        .of(1)
        .some((event) => event.kind === "page" && event.title === "Next")
    )
    expect(seen.of(1)).toContainEqual(next)
    await calls.call("navigate", { tab, to: "back", ...agent })
    await until(() =>
      seen
        .of(1)
        .some(
          (event) =>
            event.kind === "page" && event.forward === true && !event.back
        )
    )
    await calls.call("close", { tab })
    await until(() => seen.of(1).at(-1)?.kind === "ended")
    expect(seen.of(1).at(-1)).toEqual({ kind: "ended", why: "closed" })
    // What comes for it afterwards is nothing to refuse.
    expect(await calls.call("watched", { tab, watch: 1, frame: 1 })).toBeNull()
    expect(await calls.call("unwatch", { watch: 1 })).toBeNull()
    await expect(seen.watch(tab, 2)).rejects.toThrow(`There is no tab ${tab}`)
  })

  test("the hands act while a watcher's layout changes under them", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls)
    const { tree } = await snapshot(calls, tab)
    const sizes = [
      { width: 390, height: 844, scale: 3, phone: true },
      { width: 1440, height: 900, scale: 2 },
      { width: 700, height: 500 },
    ]
    let watch = 0
    const flipping = (async () => {
      for (let n = 0; n < 12; n++) {
        await seen.watch(tab, ++watch, sizes[n % sizes.length])
        await sleep(20)
      }
    })()
    for (let n = 0; n < 8; n++) {
      await act(calls, tab, {
        action: "fill",
        ref: refOf(tree, 'textbox "Name"'),
        text: `Roma ${n}`,
      })
      await act(calls, tab, {
        action: "click",
        ref: refOf(tree, 'button "Greet"'),
      })
    }
    await flipping
    const after = await snapshot(calls, tab)
    expect(after.tree).toContain("Roma 7")
    expect(after.tree).toContain("Hello")
  }, 30_000)

  /** The Person's acts from `watch` in `tab`. */
  const put = (calls: Calls, tab: number, watch: number, ...inputs: Input[]) =>
    calls.call("input", { tab, watch, inputs })
  const pointer = (
    what: "move" | "down" | "up",
    x: number,
    y: number,
    button: "none" | "left" = what === "move" ? "none" : "left"
  ): Input => ({
    kind: "pointer",
    what,
    x,
    y,
    button,
    buttons: what === "down" ? 1 : 0,
    count: what === "move" ? 0 : 1,
    mods: 0,
  })
  /** A click of the left button at `x`, `y`. */
  const click = (x: number, y: number) => [
    pointer("move", x, y),
    pointer("down", x, y),
    pointer("up", x, y),
  ]
  /** A key going down and up, with `mods` held. */
  const key = (key: string, code: string, mods = 0): Input[] =>
    (["down", "up"] as const).map((what) => ({
      kind: "key",
      what,
      key,
      code,
      mods,
      repeat: false,
    }))
  /** What `watch` heard of `kind`, in order. */
  const heard = <K extends Watching["kind"]>(
    seen: ReturnType<typeof watches>,
    watch: number,
    kind: K
  ) =>
    seen
      .of(watch)
      .filter(
        (event): event is Extract<Watching, { kind: K }> => event.kind === kind
      )
  /** Where the page's focus is, as `watch` heard it move: news of the
   * pointer's shape says it again. */
  const focus = (seen: ReturnType<typeof watches>, watch: number) =>
    heard(seen, watch, "typing").filter((one) => !one.pointer)
  const tree = async (calls: Calls, tab: number) =>
    (await snapshot(calls, tab)).tree

  test("the pointer's shape where the Person's pointer is reaches every watcher as it changes, the page's own word kept to the list (#2023)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/shapes")
    await seen.watch(tab, 1)
    // The shape is said with where the focus is, as it changes.
    const shapes = (watch: number) =>
      heard(seen, watch, "typing").flatMap((one) => one.pointer ?? [])
    const shape = () => shapes(1).at(-1) ?? "default"
    const over = async (y: number, x = 20) => {
      await put(calls, tab, 1, pointer("move", x, y))
      // Each read is apart from the last.
      await sleep(250)
      return shape()
    }
    expect(await over(20)).toBe("pointer")
    // Over the words, on their line at the top of their row; beside
    // them, and under them in their row, the arrow.
    expect(await over(48)).toBe("text")
    expect(await over(48, 190)).toBe("default")
    expect(await over(70)).toBe("default")
    expect(await over(100)).toBe("text")
    expect(await over(140)).toBe("wait")
    // A picture's fallback, and no word not on the list.
    expect(await over(180)).toBe("move")
    expect(await over(220)).toBe("default")
    expect(await over(140)).toBe("wait")
    expect(await over(260)).toBe("default")
    expect(await over(288, 30)).toBe("default")
    // A label is the arrow, by Chromium's own sheet, and so is a field
    // one may not type in.
    expect(await over(328)).toBe("default")
    expect(await over(380)).toBe("default")
    // An old word with its prefix is the word.
    expect(await over(420)).toBe("grab")
    // Words in a shadow tree, and a link in a frame, past its padding.
    expect(await over(448)).toBe("text")
    expect(await over(510)).toBe("pointer")
    expect(await over(490)).toBe("default")
    expect(await over(20)).toBe("pointer")
    // Each change is told once, and one who comes hears the last.
    const told = shapes(1)
    expect(told).toEqual([
      "pointer",
      "text",
      "default",
      "text",
      "wait",
      "move",
      "default",
      "wait",
      "default",
      "grab",
      "text",
      "pointer",
      "default",
      "pointer",
    ])
    await seen.watch(tab, 2)
    await until(() => shapes(2).length > 0)
    expect(heard(seen, 2, "typing")).toEqual([
      { kind: "typing", on: false, pointer: "pointer" },
    ])
    // The wheel scrolls the page under a still pointer: the words come
    // under it, and the shape follows.
    await over(8)
    await put(calls, tab, 1, {
      kind: "wheel",
      x: 20,
      y: 8,
      dx: 0,
      dy: 40,
      mods: 0,
    })
    await until(() => shape() === "text")
    // Back over the link, a click takes the tab to a page of words: the
    // pointer that stays has their shape.
    await put(calls, tab, 1, {
      kind: "wheel",
      x: 20,
      y: 8,
      dx: 0,
      dy: -40,
      mods: 0,
    })
    await until(() => shape() === "pointer")
    await put(calls, tab, 1, ...click(20, 8))
    await until(() => shape() === "text")
  }, 30_000)

  test("the Person clicks, types, pastes and scrolls in a tab they watch, and its watchers hear where its focus is", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    await seen.watch(tab, 2)
    // A click is the page's own: trusted, by the left button.
    await put(calls, tab, 1, ...click(100, 15))
    expect(await tree(calls, tab)).toContain("Clicked with 0")
    expect(focus(seen, 1)).toEqual([])
    // In a field, every watcher hears one types there.
    await put(calls, tab, 1, ...click(100, 55))
    const on = { kind: "typing", on: true }
    expect(focus(seen, 1)).toEqual([on])
    expect(focus(seen, 2)).toEqual([on])
    // Keys type their own text, Shift's too, and one with no text edits.
    await put(
      calls,
      tab,
      1,
      ...key("Shift", "ShiftLeft", 8).slice(0, 1),
      ...key("R", "KeyR", 8),
      ...key("Shift", "ShiftLeft").slice(1),
      ...key("o", "KeyO"),
      ...key("m", "KeyM"),
      ...key("x", "KeyX"),
      ...key("Backspace", "Backspace"),
      ...key("а", "KeyF")
    )
    expect(await tree(calls, tab)).toMatch(/textbox "Name".*: Romа$/m)
    // Text comes in where the caret is: a paste, or a phone's keyboard.
    await put(calls, tab, 2, { kind: "text", text: " и Рома" })
    expect(await tree(calls, tab)).toMatch(/textbox "Name".*: Romа и Рома$/m)
    // One who comes now hears it with the page and who drives, and the
    // pointer's shape over the field (#2023).
    await seen.watch(tab, 3)
    expect(seen.of(3).map((event) => event.kind)).toEqual([
      "page",
      "state",
      "typing",
      "frame",
    ])
    // The wheel scrolls the page.
    await put(calls, tab, 1, {
      kind: "wheel",
      x: 600,
      y: 400,
      dx: 0,
      dy: 300,
      mods: 0,
    })
    await until(async () => (await tree(calls, tab)).includes("Scrolled down"))
    // Out of the field, they hear that too; a pointer that only moves
    // asks the page nothing.
    await put(calls, tab, 2, ...click(100, 15))
    const off = { kind: "typing", on: false }
    for (const watch of [1, 2, 3])
      expect(focus(seen, watch).at(-1)).toEqual(off)
    expect(focus(seen, 1)).toEqual([on, off])
    // A tab closed for everyone ends each watch.
    await calls.call("close", { tab })
    await until(() => seen.of(3).at(-1)?.kind === "ended")
    for (const watch of [1, 2, 3])
      expect(seen.of(watch).at(-1)).toEqual({ kind: "ended", why: "closed" })
  }, 30_000)

  test("what the Person copies or cuts goes to the watch that pressed the keys, and to no other", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    await seen.watch(tab, 2)
    await put(
      calls,
      tab,
      1,
      ...click(100, 55),
      { kind: "text", text: "Roma copies" },
      // Nothing is selected yet: nothing is copied.
      ...key("c", "KeyC", 2),
      ...key("a", "KeyA", 2),
      ...key("c", "KeyC", 2)
    )
    expect(heard(seen, 1, "copied")).toEqual([
      { kind: "copied", text: "Roma copies" },
    ])
    // A cut says what it took, and takes it.
    await put(calls, tab, 2, ...key("x", "KeyX", 2))
    expect(heard(seen, 2, "copied")).toEqual([
      { kind: "copied", text: "Roma copies" },
    ])
    expect(heard(seen, 1, "copied")).toHaveLength(1)
    expect(await tree(calls, tab)).not.toContain("Roma copies")
    // Undone, its words come back: on macOS too, where an edit chord works
    // only with its command (#2023).
    await put(calls, tab, 2, ...key("z", "KeyZ", 2))
    expect(await tree(calls, tab)).toContain("Roma copies")
    // On a Cyrillic layout, by the keys' places; on QWERTZ, by the letter,
    // whose Z is at Y's place (#5734).
    await put(calls, tab, 2, ...key("ф", "KeyA", 2), ...key("ч", "KeyX", 2))
    expect(heard(seen, 2, "copied")).toHaveLength(2)
    expect(await tree(calls, tab)).not.toContain("Roma copies")
    await put(calls, tab, 2, ...key("z", "KeyY", 2))
    expect(await tree(calls, tab)).toContain("Roma copies")
    // A key that edits by itself, a step left and a letter taken back.
    await put(
      calls,
      tab,
      2,
      ...key("ArrowRight", "ArrowRight"),
      ...key("Backspace", "Backspace"),
      ...key("ArrowLeft", "ArrowLeft"),
      ...key("Backspace", "Backspace")
    )
    expect(await tree(calls, tab)).toContain("Roma cope")
    // The page's own words, selected by a triple click.
    await put(calls, tab, 1, ...click(100, 15))
    const thrice = [1, 2, 3].flatMap((count) =>
      [pointer("down", 40, 175), pointer("up", 40, 175)].map((input) => ({
        ...input,
        count,
      }))
    )
    await put(calls, tab, 1, ...thrice, ...key("c", "KeyC", 4))
    expect(heard(seen, 1, "copied").at(-1)!.text.trim()).toBe("Clicked with 0")
  }, 30_000)

  test("what the page copies itself within a second of the Person's press goes to that watch's device, and with no act, late or on an Agent's to none (#3544)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    await seen.watch(tab, 2)
    const copied = (watch: number) =>
      heard(seen, watch, "copied").map((event) => event.text)
    // By navigator.clipboard, on watch 1's click.
    await put(calls, tab, 1, ...click(100, 255))
    await until(() => copied(1).length === 1)
    expect(copied(1)).toEqual(["git clone arc"])
    // By execCommand of a field's selection, on watch 2's.
    await put(calls, tab, 2, ...click(100, 295))
    await until(() => copied(2).length === 1)
    expect(copied(2)).toEqual(["npm i banda"])
    expect(copied(1)).toEqual(["git clone arc"])
    // By execCommand of what the page's own copy event says, on watch 1's.
    await put(calls, tab, 1, ...click(100, 335))
    await until(() => copied(1).length === 2)
    expect(copied(1)).toEqual(["git clone arc", "banda up"])
    // By the page's own answer to the copy and cut of the Person's keys,
    // with nothing selected, as an editor does (#5734).
    await put(calls, tab, 2, ...click(100, 605), ...key("c", "KeyC", 2))
    await until(() => copied(2).length === 2)
    await put(calls, tab, 2, ...key("x", "KeyX", 2))
    await until(() => copied(2).length === 3)
    expect(copied(2)).toEqual(["npm i banda", "copy one line", "cut one line"])
    // With text selected it is said once, as the page has it; a copy the
    // page leaves alone, right after, is the selection's.
    await put(
      calls,
      tab,
      2,
      { kind: "text", text: "two" },
      ...key("a", "KeyA", 2),
      ...key("c", "KeyC", 2),
      ...click(100, 55),
      { kind: "text", text: "Name" },
      ...key("a", "KeyA", 2),
      ...key("c", "KeyC", 2)
    )
    await until(() => copied(2).length === 5)
    expect(copied(2).slice(3)).toEqual(["copy two", "Name"])
    // An Agent's click copies for no one.
    const { tree } = await snapshot(calls, tab)
    await act(calls, tab, {
      action: "click",
      ref: refOf(tree, 'button "Copy link"'),
    })
    // Nor as a Person only answers the dialog it opened.
    await act(calls, tab, {
      action: "click",
      ref: refOf(tree, 'button "Copy asked"'),
    })
    await put(calls, tab, 1, {
      kind: "dialog",
      dialog: seen.state(1)!.dialog!.id,
      accept: true,
    })
    await sleep(1_200)
    // Nor what the page copies with no act, or more than a second after one.
    await put(calls, tab, 1, ...click(100, 375))
    await sleep(2_000)
    expect(copied(1)).toEqual(["git clone arc", "banda up"])
    expect(copied(2)).toHaveLength(5)
  }, 30_000)

  test("the page is laid out for the watcher who acted last, and for the last of the rest once that one goes", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/layout")
    const phone = { width: 390, height: 844, scale: 3, phone: true }
    await seen.watch(tab, 1, { width: 1000, height: 700 })
    await seen.watch(tab, 2, phone)
    await seen.watch(tab, 3, { width: 800, height: 600 })
    await laidOut(calls, tab, "wide 800 high 600 ratio 1.00 mouse")
    // The first acts: the page is theirs, and their press lands in it.
    await put(calls, tab, 1, pointer("move", 5, 5))
    await laidOut(calls, tab, "wide 1000 high 700 ratio 1.00 mouse")
    // The phone taps: its page, laid out for touch.
    const finger = { id: 1, x: 40, y: 40 }
    await put(
      calls,
      tab,
      2,
      { kind: "touch", what: "start", points: [finger] },
      { kind: "touch", what: "end", points: [] }
    )
    await laidOut(calls, tab, "wide 390 high 844 ratio 2.27 touch")
    // It goes: the one who acted before it is the last of the rest.
    await calls.call("unwatch", { watch: 2 })
    await laidOut(calls, tab, "wide 1000 high 700 ratio 1.00 mouse")
    // One who acts as the page is theirs already changes nothing.
    await put(calls, tab, 1, pointer("move", 9, 9))
    await calls.call("unwatch", { watch: 1 })
    await laidOut(calls, tab, "wide 800 high 600 ratio 1.00 mouse")
  }, 30_000)

  test("a finger taps a phone's page", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1, { width: 390, height: 844, scale: 3, phone: true })
    const finger = { id: 0, x: 100, y: 15 }
    await put(
      calls,
      tab,
      1,
      { kind: "touch", what: "start", points: [finger] },
      { kind: "touch", what: "end", points: [] }
    )
    await until(async () => (await tree(calls, tab)).includes("Clicked with 0"))
    expect(await tree(calls, tab)).toContain("Touched")
    // A tap in a field brings its keyboard up.
    await put(
      calls,
      tab,
      1,
      { kind: "touch", what: "start", points: [{ id: 0, x: 100, y: 55 }] },
      { kind: "touch", what: "end", points: [] }
    )
    await until(() => focus(seen, 1).length === 1)
    expect(focus(seen, 1)).toEqual([{ kind: "typing", on: true }])
  }, 30_000)

  test("an input method's draft is the page's as it composes, and what it composed takes its place; one that ends with nothing leaves nothing (#2023)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    await put(calls, tab, 1, ...click(100, 55))
    const draft = (text: string, start = text.length): Input => ({
      kind: "draft",
      text,
      start,
      end: text.length,
    })
    const name = async () =>
      (await tree(calls, tab)).match(/textbox "Name".*?(?:: (.*))?$/m)?.[1]
    await put(calls, tab, 1, draft("にほ"))
    expect(await name()).toBe("にほ")
    expect(await tree(calls, tab)).toContain("compositionupdate にほ")
    // The input method's selection in it, as a clause it converts.
    await put(calls, tab, 1, draft("にほん", 1))
    expect(await name()).toBe("にほん")
    await put(calls, tab, 1, { kind: "text", text: "日本" })
    expect(await name()).toBe("日本")
    expect(await tree(calls, tab)).toContain("compositionend 日本")
    await put(calls, tab, 1, draft("x"))
    expect(await name()).toBe("日本x")
    await put(calls, tab, 1, draft(""))
    expect(await name()).toBe("日本")
  }, 30_000)

  test("a click whose page is long busy with it, or stops at a dialog it opens, is done once (#5424)", async () => {
    fresh()
    const calls = driver()
    const press = async (tab: number, named: string) =>
      (await calls.call(
        "act",
        {
          tab,
          by,
          action: "click",
          ref: refOf((await snapshot(calls, tab)).tree, named),
        },
        // As the engine asks: one that may be cut.
        new AbortController().signal
      )) as Shown
    const { tab } = await open(calls, "/act")
    const { dialog } = await press(tab, 'button "Alert"')
    await sleep(1_000)
    await act(calls, tab, { action: "dialog_accept", dialog: dialog!.id })
    await sleep(1_500)
    expect((await snapshot(calls, tab)).dialog).toBeNull()
    const { tab: other } = await open(calls, "/uploads")
    await press(other, 'button "Busy"')
    await sleep(1_000)
    expect(await tree(calls, other)).toContain("Busy 1")
  }, 30_000)

  test("a call the engine gives up on ends where it is: the tab's turn goes on, and what it began clicks nothing (#2023)", async () => {
    fresh()
    const calls = driver()
    const { tab } = await open(calls, "/later")
    const agent = { by, agent: true }
    const { tree } = await snapshot(calls, tab)
    const later = refOf(tree, 'button "Later"')
    const ready = refOf(tree, 'button "Ready"')
    const other = { by: "agent-2", agent: true }
    const ended = "Banda gave up on this call, and it ended."
    /** An Agent's call in the tab, and what gives it up, as the engine
     * cancels it. */
    const given = (method: string, params: Fields = {}) => {
      const cut = new AbortController()
      const call = calls.call(method, { tab, ...params, ...agent }, cut.signal)
      return [call, () => cut.abort(new Error(ended))] as const
    }
    // A click waits for its button, which is ready only later: given up
    // meanwhile, it ends, and once the button is ready no click comes.
    const [clicking, cut] = given("act", { action: "click", ref: later })
    await sleep(1_000)
    cut()
    await expect(clicking).rejects.toThrow(ended)
    await calls.call("act", { tab, action: "click", ref: ready, ...other })
    await sleep(1_500)
    expect(await snapshot(calls, tab)).toMatchObject({ title: "Later" })
    // A wait holds the tab's turn, and the calls after it wait: once
    // given up, the Agent's end at once, and the Person's goes on.
    const [waiting, unwait] = given("wait_for", { text: "Never", seconds: 20 })
    const [after, unread] = given("snapshot")
    const theirs = snapshot(calls, tab)
    await sleep(300)
    const from = Date.now()
    unwait()
    unread()
    await expect(waiting).rejects.toThrow(ended)
    await expect(after).rejects.toThrow(ended)
    await theirs
    expect(Date.now() - from).toBeLessThan(2_000)
    // Its next calls are not given up.
    await calls.call("act", { tab, action: "click", ref: later, ...agent })
    expect(await snapshot(calls, tab)).toMatchObject({ title: "Clicked" })
  }, 30_000)

  test("the Person's acts wait for no Agent's call, and stop at a dialog the page opens", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    // An Agent waits in the tab's turn for what only the Person's click
    // shows.
    const waiting = calls.call("wait_for", {
      tab,
      text: "Clicked with 0",
      seconds: 20,
      by,
      agent: true,
    }) as Promise<Shown>
    await sleep(300)
    await put(calls, tab, 1, ...click(100, 15))
    expect(await waiting).toMatchObject({ tab, dialog: null })
    // A click that opens a dialog answers, and what came after it in the
    // batch is not done: the page is stopped.
    await put(calls, tab, 1, ...click(100, 135), ...click(100, 55))
    const read = await snapshot(calls, tab)
    expect(read.dialog).toMatchObject({ kind: "alert", message: "Stop" })
    await put(calls, tab, 1, ...click(100, 55))
    expect(focus(seen, 1)).toEqual([])
    await act(calls, tab, { action: "dialog_accept", dialog: read.dialog!.id })
    await put(calls, tab, 1, ...click(100, 55))
    expect(focus(seen, 1)).toEqual([{ kind: "typing", on: true }])
  }, 30_000)

  test("the Person answers the page's dialog over its picture, every watcher hears it go, and the acts after it are done (#3502)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    await seen.watch(tab, 2)
    const dialogs = (watch: number) =>
      heard(seen, watch, "state").map((event) => event.dialog ?? null)
    expect(dialogs(1)).toEqual([null])
    // A click opens an alert: each watcher hears it.
    await put(calls, tab, 1, ...click(100, 135))
    await until(() => dialogs(2).length === 2)
    const [, shown] = dialogs(1)
    expect(shown).toMatchObject({ kind: "alert", message: "Stop" })
    // The Person's OK answers it, and their click after it is done.
    await put(
      calls,
      tab,
      2,
      { kind: "dialog", dialog: shown!.id, accept: true },
      ...click(100, 55)
    )
    expect(dialogs(1)).toEqual([null, shown, null])
    expect(dialogs(2)).toEqual([null, shown, null])
    await until(() => focus(seen, 2).length === 1)
    expect((await snapshot(calls, tab)).dialog).toBeNull()
    // An answer to it again finds it answered.
    await expect(
      put(calls, tab, 1, { kind: "dialog", dialog: shown!.id, accept: false })
    ).rejects.toThrow("The page's dialog was answered already.")
  }, 30_000)

  test("a batch too large, an input that is none, and a watch of another tab are refused", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    const other = await open(calls, "/next")
    await seen.watch(tab, 1)
    await seen.watch(other.tab, 2)
    const many = Array.from({ length: 257 }, () => pointer("move", 1, 1))
    await expect(put(calls, tab, 1, ...many)).rejects.toThrow(
      "A batch has 256 inputs at most."
    )
    await put(calls, tab, 1, ...many.slice(1))
    const long = { kind: "text", text: "a".repeat(64 * 1024 + 1) } as const
    await expect(put(calls, tab, 1, long)).rejects.toThrow(
      "A batch has 64 KB of text at most."
    )
    for (const none of [
      { kind: "poke" },
      { kind: "pointer", what: "down", x: "1", y: 2 },
      { kind: "key", what: "down", key: "a" },
      { kind: "touch", what: "start", points: [{ x: 1 }] },
      { kind: "draft", text: "ab", start: 0, end: 3 },
      { kind: "draft", text: "ab", start: 2, end: 1 },
    ])
      await expect(
        put(calls, tab, 1, none as unknown as Input)
      ).rejects.toMatchObject({ code: "invalid" })
    // Only a watch of the tab acts in it: another's, or one that ended.
    await expect(put(calls, tab, 2, pointer("move", 1, 1))).rejects.toThrow(
      `The watch 2 is none of tab ${tab}'s.`
    )
    await calls.call("unwatch", { watch: 1 })
    await expect(put(calls, tab, 1, pointer("move", 1, 1))).rejects.toThrow(
      `The watch 1 is none of tab ${tab}'s.`
    )
    expect(await tree(calls, tab)).not.toContain("Clicked")
  }, 30_000)

  test("one who only looks is pictured the page and changes nothing of it: its layout, nor a file chooser, which they do not answer (#3418)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/layout")
    const desk = { width: 1000, height: 700 }
    const looks = {
      width: 390,
      height: 844,
      scale: 3,
      phone: true,
      looks: true,
    }
    const DESK = "wide 1000 high 700 ratio 1.00 mouse"
    await seen.watch(tab, 1, desk)
    await laidOut(calls, tab, DESK)
    await seen.watch(tab, 2, looks)
    await until(() => seen.frames(2).length > 0)
    await laidOut(calls, tab, DESK)
    await calls.call("unwatch", { watch: 1 })
    await laidOut(calls, tab, DESK)
    // Watched by one who only looks, a chooser an Agent's click opens is
    // cancelled, as with no watcher.
    const other = (await open(calls, "/act")).tab
    await seen.watch(other, 3, looks)
    const { tree: read } = await snapshot(calls, other)
    await act(calls, other, {
      action: "click",
      ref: refOf(read, 'button "File"'),
    })
    await until(async () =>
      (await tree(calls, other)).includes("No file chosen")
    )
    expect(seen.state(3)?.chooser).toBeUndefined()
  }, 30_000)

  test("a page's file chooser is said to its watches and takes the machine's file the Person gives it, or none, once (#3559)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    const notes = join(folder, "notes.txt")
    writeFileSync(notes, "twelve bytes")
    const chooser = async () => {
      await until(() => !!seen.state(1)?.chooser)
      return seen.state(1)!.chooser!
    }
    const files = (id: string, ...paths: string[]): Input => ({
      kind: "files",
      chooser: id,
      files: paths,
    })
    await put(calls, tab, 1, ...click(100, 95))
    const first = await chooser()
    expect(first.multiple).toBe(false)
    await put(calls, tab, 1, files(first.id, notes))
    await until(async () =>
      (await tree(calls, tab)).includes("Files notes.txt 12")
    )
    expect(seen.state(1)?.chooser).toBeUndefined()
    // Answered once: a second answer is refused in words.
    await expect(put(calls, tab, 1, files(first.id, notes))).rejects.toThrow(
      "The page's file chooser was answered already."
    )
    // None given: the page hears it cancelled, and goes on.
    await put(calls, tab, 1, ...click(100, 95))
    const second = await chooser()
    await expect(
      put(calls, tab, 1, files(second.id, join(folder, "none.txt")))
    ).rejects.toThrow("none.txt is no file on this machine.")
    await put(calls, tab, 1, files(second.id))
    await until(async () => (await tree(calls, tab)).includes("No file chosen"))
    await put(calls, tab, 1, ...click(100, 15))
    expect(await tree(calls, tab)).toContain("Clicked with 0")
    // One open as the last watcher goes is cancelled; with none to
    // answer them, the next are cancelled as they open, as an Agent's
    // click opens one.
    await put(calls, tab, 1, ...click(100, 95))
    await chooser()
    await put(calls, tab, 1, ...click(100, 15))
    await calls.call("unwatch", { watch: 1 })
    await until(async () => (await tree(calls, tab)).includes("No file chosen"))
    const { tree: read } = await snapshot(calls, tab)
    await act(calls, tab, { action: "click", ref: refOf(read, 'button "Go"') })
    await act(calls, tab, {
      action: "click",
      ref: refOf(read, 'button "File"'),
    })
    await until(async () => (await tree(calls, tab)).includes("No file chosen"))
  }, 30_000)

  test("an Agent gives a page the machine's files by its field or its upload button, and hears where that opens none (#4998)", async () => {
    fresh()
    const calls = driver({ opens: 1_000 })
    const seen = watches(calls)
    const { tab } = await open(calls, "/uploads")
    const plan = join(folder, "plan.txt")
    const more = join(folder, "more.txt")
    writeFileSync(plan, "a plan")
    writeFileSync(more, "more")
    const { tree: read } = await snapshot(calls, tab)
    const upload = (named: string, ...files: string[]) =>
      act(calls, tab, { action: "upload", ref: refOf(read, named), files })
    const says = (text: string) =>
      until(async () => (await tree(calls, tab)).includes(text))
    await upload('button "One"', plan)
    await says("Files plan.txt a plan")
    await upload('button "Upload"', plan, more)
    await says("Files plan.txt a plan, more.txt more")
    // Pressed once, however long the page is busy with it.
    await upload('button "Busy"', plan)
    await until(async () => !(await tree(calls, tab)).includes("more.txt"))
    await sleep(1_000)
    await says("Busy 1")
    expect(await tree(calls, tab)).not.toContain("Cancels")
    // More than the field takes: refused, and the page hears a cancel.
    await expect(upload('button "One"', plan, more)).rejects.toThrow(
      "The page takes one file there."
    )
    await says("Cancelled")
    // One that opens none says so, with what the press did.
    const none = await upload('button "Nothing"', plan)
    expect(none).toMatchObject({ no_chooser: true })
    expect(none.opened).toHaveLength(1)
    await says("Pressed")
    await expect(upload('button "Whole"', plan)).rejects.toThrow(
      "The page takes a folder there, not files."
    )
    // What the page does with the file at once is said: on a busy machine
    // its tab may open after that, so more than one try.
    let opened = 0
    for (const file of [plan, more, plan, more]) {
      const sends = await upload('button "Sends"', file)
      expect(sends.no_chooser).toBeUndefined()
      opened = sends.opened.length
      if (opened) break
    }
    expect(opened).toBeGreaterThan(0)
    // An Agent's click on it is cancelled as before, once.
    await act(calls, tab, {
      action: "click",
      ref: refOf(read, 'button "One"'),
    })
    await says("Cancels 2")
    await sleep(300)
    expect(await tree(calls, tab)).toContain("Cancels 2")
    // A field in another site's frame.
    await upload('button "Inner"', plan)
    await says("Framed plan.txt")

    // A Person who watches sees the step and is asked for no file; the
    // next chooser, an Agent's click opens, waits for them as before.
    await seen.watch(tab, 1)
    await upload('button "Upload"', more)
    await says("Files more.txt more")
    expect(seen.state(1)?.chooser).toBeUndefined()
    await act(calls, tab, {
      action: "click",
      ref: refOf(read, 'button "Upload"'),
    })
    await until(() => !!seen.state(1)?.chooser)
    await calls.call("unwatch", { watch: 1 })
    await says("Cancelled")
    // With none to answer, it is cancelled as it opens.
    await act(calls, tab, {
      action: "click",
      ref: refOf(read, 'button "Upload"'),
    })
    expect(await tree(calls, tab)).not.toContain("Files")

    // One asked of a Person when an Agent uploads there is the Agent's,
    // and the Person is asked no more.
    await seen.watch(tab, 2)
    await act(calls, tab, {
      action: "click",
      ref: refOf(read, 'button "Upload"'),
    })
    await until(() => !!seen.state(2)?.chooser)
    await upload('button "Upload"', plan)
    await until(() => !seen.state(2)?.chooser)
    await says("Files plan.txt a plan")
    // One a Person opens while an Agent's upload waits is that Person's.
    const { profile: where } = profile()
    const tabs = async () =>
      ((await calls.call("tabs", { profile: where })) as unknown[]).length
    const were = await tabs()
    const waits = upload('button "Nothing"', plan).catch(String)
    // A snapshot waits for the upload: that it was pressed, its tab says.
    await until(async () => (await tabs()) > were)
    await put(calls, tab, 2, ...click(20, 10))
    await until(() => !!seen.state(2)?.chooser)
    expect(await waits).toContain("Your Person acted in the page meanwhile")
    await calls.call("unwatch", { watch: 2 })
    await says("Cancelled")

    // A page that closes as it has the files may have used them.
    await act(calls, tab, {
      action: "click",
      ref: refOf(read, 'button "Picks"'),
    })
    const pickers = async () =>
      ((await calls.call("tabs", { profile: where })) as SeenTab[]).filter(
        (one) => one.url.endsWith("/picker")
      )
    await until(async () => (await pickers()).length > 0)
    const picker = (await pickers())[0]!.id
    await expect(
      act(calls, picker, {
        action: "upload",
        ref: refOf((await snapshot(calls, picker)).tree, 'button "Picked"'),
        files: [plan],
      })
    ).rejects.toMatchObject({
      code: "may_have_run",
      message: "The page was given the files and closed.",
    })

    // The page asks first: its dialog is the answer, no file is given,
    // and nothing is pressed again once it is answered, late.
    const asks = (await calls.call(
      "act",
      {
        tab,
        by,
        action: "upload",
        ref: refOf(read, 'button "Ask"'),
        files: [plan],
      },
      new AbortController().signal
    )) as Shown
    expect(asks).toMatchObject({
      no_chooser: true,
      dialog: { message: "First" },
    })
    await sleep(1_000)
    await act(calls, tab, { action: "dialog_accept", dialog: asks.dialog!.id })
    await says("Cancelled")
    await sleep(1_500)
    expect((await snapshot(calls, tab)).dialog).toBeNull()
  }, 120_000)

  test("an Agent's files go to the field it named, never to one that an act before opens late, and a Person's own chooser is left to them (#4998)", async () => {
    fresh()
    const calls = driver({ opens: 1_000 })
    const seen = watches(calls)
    const { tab } = await open(calls, "/uploads")
    const plan = join(folder, "plan.txt")
    const more = join(folder, "more.txt")
    writeFileSync(plan, "a plan")
    writeFileSync(more, "more")
    const { tree: read } = await snapshot(calls, tab)
    const press = (named: string) =>
      act(calls, tab, { action: "click", ref: refOf(read, named) })
    // Another file each time: the one it holds is no change to the page.
    const upload = (file: string) =>
      act(calls, tab, {
        action: "upload",
        ref: refOf(read, 'button "One"'),
        files: [file],
      })
    const says = (text: string) =>
      until(async () => (await tree(calls, tab)).includes(text))
    const chooser = () => seen.state(1)?.chooser

    // The Agent's own click opens one late: it is cancelled.
    await press('button "Late"')
    await upload(plan)
    await says("Files plan.txt a plan")
    await says("Cancels 1")
    // So is one the page opens once a Person answered the dialog of the
    // Agent's click.
    await seen.watch(tab, 1)
    await press('button "Replace"')
    await sleep(1_200)
    await put(calls, tab, 1, {
      kind: "dialog",
      dialog: seen.state(1)!.dialog!.id,
      accept: true,
    })
    await upload(more)
    await says("Files more.txt more")
    await says("Cancels 2")

    // One a Person's press opens is theirs, late too: nothing is pressed
    // while they choose, whatever the Agent did since.
    await put(calls, tab, 1, ...click(150, 320))
    await act(calls, tab, { action: "scroll", direction: "down" })
    await expect(upload(plan)).rejects.toThrow(
      "Your Person chooses a file for this page now"
    )
    expect(chooser()).toMatchObject({ multiple: true })
    await put(calls, tab, 1, {
      kind: "files",
      chooser: chooser()!.id,
      files: [],
    })
    await says("Cancels 3")
    // So is one that opens once they answered the dialog of their press,
    // however long they read it.
    await put(calls, tab, 1, ...click(150, 420))
    await until(() => !!seen.state(1)?.dialog)
    await sleep(1_200)
    await put(calls, tab, 1, {
      kind: "dialog",
      dialog: seen.state(1)!.dialog!.id,
      accept: true,
    })
    await act(calls, tab, { action: "scroll", direction: "up" })
    await expect(upload(plan)).rejects.toThrow(
      "Your Person chooses a file for this page now"
    )
    await put(calls, tab, 1, {
      kind: "files",
      chooser: chooser()!.id,
      files: [],
    })
    await says("Cancels 4")
    // Nor while they act on and on.
    let acts = true
    const on = (async () => {
      for (; acts; await sleep(300))
        await put(calls, tab, 1, ...click(150, 600))
    })()
    await expect(upload(plan)).rejects.toThrow(
      "Your Person acts in the page now"
    )
    acts = false
    await on
    expect(chooser()).toBeUndefined()
    await upload(plan)
    await says("Files plan.txt a plan")
  }, 60_000)

  test("a Person's file chooser gives way to none, and takes no file where the page takes a folder (#5425)", async () => {
    fresh()
    asked.length = 0
    const calls = driver({ opens: 1_000 })
    const seen = watches(calls)
    const { tab } = await open(calls, "/uploads")
    const plan = join(folder, "plan.txt")
    writeFileSync(plan, "a plan")
    let { tree: read } = await snapshot(calls, tab)
    const says = (text: string) =>
      until(async () => (await tree(calls, tab)).includes(text))
    const chooser = () => seen.state(1)?.chooser
    const answer = (...files: string[]) =>
      put(calls, tab, 1, { kind: "files", chooser: chooser()!.id, files })
    const press = (named: string) =>
      act(calls, tab, { action: "click", ref: refOf(read, named) })
    const accept = () =>
      put(calls, tab, 1, {
        kind: "dialog",
        dialog: seen.state(1)!.dialog!.id,
        accept: true,
      })
    await seen.watch(tab, 1)

    // They press a field as an Agent's upload waits for one that opens
    // late: theirs stays, and the late one is cancelled.
    const waits = act(calls, tab, {
      action: "upload",
      ref: refOf(read, 'button "Slow"'),
      files: [plan],
    }).catch(String)
    await until(() => asked.includes("/pressed"))
    await put(calls, tab, 1, ...click(20, 10))
    expect(await waits).toContain("Your Person acted in the page meanwhile")
    await until(() => !!chooser())
    const first = chooser()!
    expect(first.multiple).toBe(false)
    await says("Cancels 1")
    expect(chooser()).toEqual(first)
    // So does an Agent's click change nothing of it.
    await press('button "Upload"')
    await says("Cancels 2")
    expect(chooser()).toEqual(first)
    // Nor one of the same field, which hears no cancel.
    await press('button "One"')
    // Nor one they press for themselves.
    await put(calls, tab, 1, ...click(150, 320))
    await says("Cancels 3")
    expect(chooser()).toEqual(first)
    await answer(plan)
    await says("Files plan.txt a plan")

    // The field they answer, opened again as it takes a folder now, is
    // the same chooser still, and takes no file.
    await put(calls, tab, 1, ...click(20, 10))
    await until(() => !!chooser())
    const { id } = chooser()!
    await press('button "Turn"')
    await until(() => chooser()?.multiple === true)
    expect(chooser()!.id).toBe(id)
    await expect(answer(plan)).rejects.toThrow(
      "The page takes a folder there, not files."
    )
    await answer()
    await says("Cancels 4")

    // A field of a folder drops a file: refused, and it waits on.
    await press('button "Whole"')
    await until(() => !!chooser())
    await expect(answer(plan)).rejects.toThrow(
      "The page takes a folder there, not files."
    )
    expect(chooser()).toBeDefined()
    await answer()
    expect(chooser()).toBeUndefined()

    // A page stopped at a dialog as it opened one: its dialog first, and
    // that is answered still.
    await press('button "Tell"')
    await until(() => !!chooser() && !!seen.state(1)?.dialog)
    await expect(answer(plan)).rejects.toThrow(
      "The page waits for its dialog: answer that first."
    )
    await accept()
    // Another file than it holds: the same is no change to the page.
    const more = join(folder, "more.txt")
    writeFileSync(more, "more")
    await answer(more)
    await says("Files more.txt more")

    // One whose field the page took out since is theirs still.
    await put(calls, tab, 1, ...click(150, 520))
    await until(() => !!chooser())
    const made = chooser()!
    await sleep(700)
    await press('button "Upload"')
    await sleep(500)
    expect(chooser()).toEqual(made)
    await answer(plan)
    await says("Made plan.txt")

    // They cancel one while a dialog stops the page: it is gone at once,
    // the dialog is answered still, and the page hears of the cancel.
    await press('button "Tell"')
    await until(() => !!chooser() && !!seen.state(1)?.dialog)
    await answer()
    expect(chooser()).toBeUndefined()
    await accept()
    await says("Cancelled")

    // One that opened as the page went is not shown on the next.
    await put(calls, tab, 1, ...click(20, 10))
    await until(() => !!chooser())
    await press('button "Leaves"')
    await until(() => !chooser())
    await sleep(500)
    expect(chooser()).toBeUndefined()
    await calls.call("navigate", { tab, to: "back", by })
    await says("Upload")
    ;({ tree: read } = await snapshot(calls, tab))

    // A page too busy to say what its field takes is given nothing later.
    await put(calls, tab, 1, ...click(20, 10))
    await until(() => !!chooser())
    await press('button "Stuck"')
    await sleep(500)
    await expect(answer(more)).rejects.toThrow("The page is busy")
    await answer()
    await says("Cancelled")
    expect(await tree(calls, tab)).not.toContain("Files more.txt")
  }, 60_000)

  test("a file or an answer given up on while the page was busy goes to it no more, and a press does (#5454)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/uploads")
    const plan = join(folder, "plan.txt")
    writeFileSync(plan, "a plan")
    const { tree: read } = await snapshot(calls, tab)
    const says = (text: string) =>
      until(async () => (await tree(calls, tab)).includes(text))
    const press = (named: string) =>
      act(calls, tab, { action: "click", ref: refOf(read, named) })
    const chooser = () => seen.state(1)?.chooser
    // What the engine does once it gave a call up, as one that is late.
    const gaveUp = (...inputs: Input[]) => {
      const cut = new AbortController()
      const params = { tab, watch: 1, inputs }
      const answer = calls.call("input", params, cut.signal).catch(String)
      cut.abort(new Refusal({ message: "Given up." }))
      return answer
    }
    await seen.watch(tab, 1)
    await put(calls, tab, 1, ...click(20, 10))
    await until(() => !!chooser())
    const { id } = chooser()!
    // The page is busy with their press as they give the file.
    await press('button "Stuck"')
    await sleep(500)
    const pressed = put(calls, tab, 1, ...click(400, 700))
    const given = gaveUp({ kind: "files", chooser: id, files: [plan] })
    const dropped = gaveUp({ kind: "drop", x: 20, y: 10, files: [plan] })
    // "Late", which opens a chooser: another than the one they answer.
    const opens = gaveUp(...click(150, 320))
    expect(await given).toContain("Given up.")
    expect(await dropped).toContain("Given up.")
    await pressed
    expect(await opens).toBeNull()
    await says("Cancels 1")
    expect(await tree(calls, tab)).not.toContain("Files")
    // The chooser waits on, for what they choose now.
    expect(chooser()?.id).toBe(id)
    await put(calls, tab, 1, { kind: "files", chooser: id, files: [] })
    await says("Cancels 2")

    // So with files on their way to the page as it got busy.
    await press('button "Stuck"')
    await sleep(500)
    const late = new AbortController()
    const params = {
      tab,
      watch: 1,
      inputs: [{ kind: "drop", x: 20, y: 10, files: [plan] }],
    }
    const drops = calls.call("input", params, late.signal).catch(String)
    await sleep(500)
    late.abort(new Refusal({ message: "Given up." }))
    expect(await drops).toContain("Given up.")
    expect(await tree(calls, tab)).not.toContain("Files")
    await put(calls, tab, 1, { kind: "drop", x: 20, y: 10, files: [plan] })
    await says("Files plan.txt a plan")

    // So with a dialog: what they answer after is what is done.
    await press('button "Tell"')
    await until(() => !!seen.state(1)?.dialog)
    const { dialog } = seen.state(1)!
    const answer: Input = { kind: "dialog", dialog: dialog!.id, accept: true }
    expect(await gaveUp(answer)).toContain("Given up.")
    expect(seen.state(1)?.dialog).toEqual(dialog)
    await put(calls, tab, 1, answer)
    await until(() => !seen.state(1)?.dialog)
  }, 60_000)

  test("the machine's files the Person drops on a page reach it there, as a drop of its own system's (#3610)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    const notes = join(folder, "notes.txt")
    const shot = join(folder, "shot.png")
    writeFileSync(notes, "twelve bytes")
    writeFileSync(shot, "png")
    const drop = (y: number, ...files: string[]): Input => ({
      kind: "drop",
      x: 100,
      y,
      files,
    })
    await put(calls, tab, 1, drop(425, notes, shot))
    await until(async () =>
      (await tree(calls, tab)).includes(
        "Dropped notes.txt 12, shot.png 3 at 25"
      )
    )
    // A file the machine has not, or none, is refused in words, and the
    // page hears nothing.
    await expect(
      put(calls, tab, 1, drop(425, notes, join(folder, "none.txt")))
    ).rejects.toThrow("none.txt is no file on this machine.")
    await expect(put(calls, tab, 1, drop(425, folder))).rejects.toThrow(
      `${basename(folder)} is a folder: a page takes files.`
    )
    await expect(put(calls, tab, 1, drop(425))).rejects.toThrow(
      "A drop has a file at least."
    )
    // Dropped where nothing takes it, the page does not go to the file.
    await put(calls, tab, 1, drop(15, notes), ...click(100, 15))
    await until(async () => (await tree(calls, tab)).includes("Clicked with 0"))
  }, 30_000)

  test("the machine's files pasted where the page's focus is reach it, and a page that takes none says so (#3618)", async () => {
    fresh()
    const calls = driver()
    const seen = watches(calls)
    const { tab } = await open(calls, "/act")
    await seen.watch(tab, 1)
    const notes = join(folder, "notes.txt")
    writeFileSync(notes, "twelve bytes")
    const paste = (...files: string[]): Input => ({ kind: "paste", files })
    await put(calls, tab, 1, ...click(100, 485), paste(notes))
    await until(async () =>
      (await tree(calls, tab)).includes("Pasted notes.txt 12")
    )
    // A field that takes no file: the Person hears so in words.
    await put(calls, tab, 1, ...click(100, 55))
    await expect(put(calls, tab, 1, paste(notes))).rejects.toThrow(UNPASTED)
    await expect(put(calls, tab, 1, paste())).rejects.toThrow(
      "A paste has a file at least."
    )
  }, 30_000)

  // The program as the engine starts it: it has no way to start Chromium
  // without its sandbox, so this runs only where the system allows it.
  test.skipIf(!SANDBOX)(
    "the built program answers on its lines, outlives a page that calls Playwright's binding with junk (#5375), and ends with its input",
    async () => {
      fresh()
      const built = join(import.meta.dirname, "../dist/browser-driver.mjs")
      execFileSync(process.execPath, [
        join(import.meta.dirname, "../build.mjs"),
      ])
      expect(existsSync(built)).toBe(true)
      const where = profile()
      const child = spawn(
        process.execPath,
        [built, "--chromium", CHROMIUM!, "--first-tab", "5"],
        {
          stdio: ["pipe", "pipe", "inherit"],
        }
      )
      const answers = createInterface({ input: child.stdout })[
        Symbol.asyncIterator
      ]()
      const says = (id: number, method: string, params: object) => {
        child.stdin.write(`${JSON.stringify({ id, method, params })}\n`)
        return answered(answers)
      }
      expect(
        await says(1, "open", { ...where, url: `${origin}/`, by })
      ).toMatchObject({ id: 1, ok: { tab: 5, title: "Home" } })
      const junk = await says(2, "open", {
        ...where,
        url: `${origin}/junk`,
        by,
      })
      expect(junk).toMatchObject({ id: 2, ok: { tab: 6 } })
      const read = await says(3, "snapshot", { tab: 6, by })
      expect(JSON.stringify(read)).toContain("called it")
      expect(await says(4, "snapshot", { tab: 5, by })).toMatchObject({
        id: 4,
        ok: { title: "Home" },
      })
      child.stdin.end()
      const code = await new Promise((done) => child.once("exit", done))
      expect(code).toBe(0)
      expect(running(where.profile)).toEqual([])
      expect(basename(built)).toBe("browser-driver.mjs")
    }
  )
  test("a Visual's page is laid out in a Chromium with no profile: its heights at each width, and its picture, its height and its console", async () => {
    fresh()
    const calls = driver()
    // As wide as its place to 600, and half as tall.
    // Dressed, as the engine sends it.
    const box = `<!doctype html>${DRESS}<div style="width:600px;max-width:100%;aspect-ratio:2;background:#f00"></div>`
    // Banda's sheet pads the page 8px each side.
    expect(
      await calls.call("heights", { html: box, widths: [416, 720] })
    ).toEqual([
      { width: 416, height: 216 },
      { width: 720, height: 316 },
    ])

    // The nine widths the engine asks for a show (`FIT_WIDTHS`).
    const nine = [320, 423, 526, 629, 732, 835, 938, 1041, 1144]
    expect(await calls.call("heights", { html: box, widths: nine })).toEqual(
      nine.map((width) => ({
        width,
        height: Math.ceil(Math.min(width - 16, 600) / 2) + 16,
      }))
    )

    const size = (png: string) => {
      const bytes = Buffer.from(png, "base64")
      expect(bytes.subarray(1, 4).toString()).toBe("PNG")
      return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)]
    }
    // The page is its response's alone: an origin of no site, which
    // leaves for no other page.
    const page = `${box}<script>console.error("origin " + origin); console.log("quiet"); location.href = "${origin}/next"</script>`
    const checked = (await calls.call("lay_out", {
      html: page,
      width: 720,
      appearance: "dark",
    })) as {
      width: number
      height: number
      console: unknown[]
      pictures: { mime: string; data: string }[]
      appearances: string[]
    }
    expect(checked).toMatchObject({
      width: 720,
      height: 316,
      console: [{ level: "error", text: "origin null" }],
      appearances: ["dark"],
    })
    expect(checked.pictures).toHaveLength(1)
    expect(checked.pictures[0]!.mime).toBe("image/png")
    expect(size(checked.pictures[0]!.data)).toEqual([720, 316])

    // What a script throws and nothing catches is an error of its console.
    const thrown = (await calls.call("lay_out", {
      html: `${box}<script>console.warn("careful"); nope()</script>`,
      width: 720,
      appearance: "dark",
    })) as typeof checked
    expect(thrown.console).toEqual([
      { level: "warning", text: "careful" },
      { level: "error", text: "Uncaught ReferenceError: nope is not defined" },
    ])

    // A page taller than the check pictures says its whole height, and
    // its picture is no longer than a model reads one.
    const tall = (await calls.call("lay_out", {
      html: '<!doctype html><div style="height:6000px"></div>',
      width: 720,
      appearance: "light",
    })) as typeof checked
    expect(tall.height).toBe(6016)
    expect(tall.appearances).toEqual(["light"])

    // Asked for neither scheme, it is laid out in both, dark first: one
    // console, the taller height.
    const both = (await calls.call("lay_out", {
      html: `${box}<script>console.warn("careful")</script>`,
      width: 720,
    })) as typeof checked
    expect(both).toMatchObject({
      height: 316,
      console: [{ level: "warning", text: "careful" }],
      appearances: ["dark", "light"],
    })
    expect(both.pictures).toHaveLength(2)
    expect(size(tall.pictures[0]!.data)).toEqual([282, 1568])

    // What it is asked amiss is refused.
    await expect(
      calls.call("heights", { html: box, widths: [] })
    ).rejects.toMatchObject({ code: "invalid" })
    await expect(
      calls.call("lay_out", { html: box, width: 0 })
    ).rejects.toMatchObject({ code: "invalid" })
  })
})
