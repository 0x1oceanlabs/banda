/**
 * The blocker of a machine's tabs (#2068): Ghostery's engine with EasyList,
 * EasyPrivacy and uBlock Origin's lists, as the window's blocks in the
 * Person's pages. It fails the requests the lists name, or answers them
 * with the stand-in the lists give in their place; it hides no element,
 * and a WebSocket is not paused, so not stopped. Whether a Project's tabs
 * block is the engine's to say, with each `open`.
 */
import {
  adsAndTrackingLists,
  FiltersEngine,
  Request,
  type BlockingResponse,
} from "@ghostery/adblocker"
import type { BrowserContext, CDPSession } from "playwright-core"
import { keptLists, type Lists } from "./lists"
import { messageOf } from "./refusal"

/** The lists the machine's tabs block by, shared by every profile that
 * blocks: without what names elements, which it never hides. */
export const lists = (
  kept: string | undefined,
  log: (line: string) => void
): Lists<FiltersEngine> =>
  keptLists({
    kept,
    read: (bytes) => FiltersEngine.deserialize(bytes),
    build: (got) =>
      FiltersEngine.fromLists(got, adsAndTrackingLists, {
        loadCosmeticFilters: false,
      }),
    log: (line) => log(`browser-driver: ${line}`),
  })

/** Turns blocking on and off in the whole Chromium of `context`, all its
 * tabs, in the order asked: what it answers ends once the next page opened is as asked.
 *
 * It pauses requests by `Fetch` on the browser itself, not by Playwright's
 * `route`: that one answers a page's CORS preflights in the site's place,
 * so a page could send what the site refuses, and knows no frame of a
 * page another page opens. */
export function blocking(
  context: BrowserContext,
  lists: Lists<FiltersEngine>,
  log: (line: string) => void
): (on: boolean) => Promise<void> {
  let session: Promise<CDPSession> | undefined
  let blocks = false
  let last = Promise.resolve()
  const set = async (on: boolean) => {
    if (on) await lists.ready()
    if (on === blocks) return
    const cdp = await (session ??= listening(context, lists))
    await (on ? cdp.send("Fetch.enable") : cdp.send("Fetch.disable"))
    blocks = on
  }
  return (on) =>
    (last = last
      .then(() => set(on))
      .catch((error: unknown) => {
        session = undefined
        log(
          `browser-driver: the blocker was not turned ${on ? "on" : "off"}: ${messageOf(error)}`
        )
      }))
}

async function listening(
  context: BrowserContext,
  lists: Lists<FiltersEngine>
): Promise<CDPSession> {
  const cdp = await context.browser()!.newBrowserCDPSession()
  /** The address of each page, by its main frame's id. */
  const pages = new Map<string, string>()
  /** The site each other frame last went to, by its id. */
  const frames = new Map<string, string | undefined>()
  type Known = { targetInfo: { targetId: string; type: string; url: string } }
  const known = ({ targetInfo: { targetId, type, url } }: Known) => {
    if (type === "page") pages.set(targetId, url)
  }
  cdp.on("Target.targetCreated", known)
  cdp.on("Target.targetInfoChanged", known)
  cdp.on("Target.targetDestroyed", ({ targetId }) => pages.delete(targetId))
  cdp.on("Fetch.requestPaused", (paused) => {
    const { requestId, request, frameId, resourceType } = paused
    // Its page may be gone by now.
    const answer = (said: Promise<unknown>) => void said.catch(() => {})
    const goes = () => answer(cdp.send("Fetch.continueRequest", { requestId }))
    const navigates = resourceType === "Document"
    // The page's own address always loads, whoever opened it.
    if (navigates && pages.has(frameId)) return goes()
    const { Referer, Origin } = request.headers
    // Who asks: the page, else what the request says, else its frame.
    const asks = navigates
      ? [Referer, Origin]
      : [pages.get(frameId), Referer, Origin, frames.get(frameId)]
    if (navigates) frames.set(frameId, sites([request.url])[0])
    const by = sites(asks)[0]
    const named = names(lists.now(), {
      url: request.url,
      type: navigates ? "sub_frame" : resourceType.toLowerCase(),
      // Said by none, it is of one of the pages there are.
      by: by === undefined ? sites([...pages.values()]) : [by],
    })
    if (!named) return goes()
    if (!named.redirect)
      return answer(
        cdp.send("Fetch.failRequest", {
          requestId,
          errorReason: "BlockedByClient",
        })
      )
    const answered = standIn(named.redirect, request.headers)
    answer(cdp.send("Fetch.fulfillRequest", { requestId, ...answered }))
  })
  await cdp.send("Target.setDiscoverTargets", { discover: true })
  return cdp
}

/** The answer that gives a request the lists' `redirect` in the site's
 * place, as a request with credentials takes it, and its preflight. */
function standIn(
  { body, contentType }: NonNullable<BlockingResponse["redirect"]>,
  asked: Record<string, string>
) {
  const [type, encoded] = contentType.split(";base64")
  const headers = {
    "Content-Type": type!,
    "Access-Control-Allow-Origin": asked.Origin ?? "*",
    "Access-Control-Allow-Credentials": "true",
    "Access-Control-Allow-Headers":
      asked["Access-Control-Request-Headers"] ?? "*",
    "Access-Control-Allow-Methods":
      asked["Access-Control-Request-Method"] ?? "*",
  }
  return {
    responseCode: 200,
    responseHeaders: Object.entries(headers).map(([name, value]) => ({
      name,
      value,
    })),
    body: encoded === undefined ? Buffer.from(body).toString("base64") : body,
  }
}

/** The web sites of `addresses`, a `blob:`'s own site too: none of a blank
 * page, nor of a sandboxed frame's "null". */
const sites = (addresses: (string | undefined)[]) =>
  addresses
    .map((address) => URL.parse(address ?? "")?.origin ?? "")
    .filter((site) => site.startsWith("http"))

/** What `engine`'s lists say of a request they name, whichever of `by`
 * asks for it; none of one they do not. */
function names(
  engine: FiltersEngine | null,
  { url, type, by }: { url: string; type: string; by: string[] }
): BlockingResponse | undefined {
  type Asked = Parameters<typeof Request.fromRawDetails>[0]
  try {
    const said = (by.length ? by : [""]).map((sourceUrl) =>
      engine?.match(Request.fromRawDetails({ url, type, sourceUrl } as Asked))
    )
    return said.every((one) => one?.match) ? said[0] : undefined
  } catch {
    // One it cannot read goes on: thrown here, it would end the driver.
    return undefined
  }
}
