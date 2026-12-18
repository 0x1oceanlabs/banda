/**
 * A machine's tab's page icon, as the list of its tabs says it (#4343):
 * the image at an address its page names, as a `data:` address. It is
 * fetched from the driver with no cookie, only over http(s), and its size
 * is capped as it is read. What each address gave is kept, by address,
 * for the tabs that name it after: an answer that was no icon too, but
 * not one that did not come, which the next load asks again.
 */

/** The most an icon may weigh: a larger one is none, as it goes with each
 * list of the tabs. */
export const ICON_MOST = 16 * 1024

/** The longest `data:` address of an icon a page writes in itself: as
 * long as one of `ICON_MOST` fetched. */
const ICON_TEXT = Math.ceil((ICON_MOST * 4) / 3) + 64

/** How long one address may take to answer. */
const ICONING = 5_000

/** The most addresses whose answer is kept: the latest. */
const KEPT = 64

/** What each address gave: its icon, or `null` where it was none. */
const kept = new Map<string, string | null>()

/** The icon at `from`, as a `data:` address: none where it is no image,
 * weighs more than `ICON_MOST`, or did not answer. */
export async function iconAt(from: string): Promise<string | undefined> {
  if (from.startsWith("data:"))
    return from.startsWith("data:image/") && from.length <= ICON_TEXT
      ? from
      : undefined
  if (!/^https?:/.test(from)) return undefined
  if (kept.has(from)) return kept.get(from) ?? undefined
  const icon = await fetched(from)
  if (icon === undefined) return undefined
  kept.delete(from)
  kept.set(from, icon)
  if (kept.size > KEPT) kept.delete(kept.keys().next().value!)
  return icon ?? undefined
}

/** The icon at `from`; `null` where it answered with none, `undefined`
 * where it did not answer. */
async function fetched(from: string): Promise<string | null | undefined> {
  try {
    const response = await fetch(from, { signal: AbortSignal.timeout(ICONING) })
    const type = response.headers.get("content-type")?.split(";")[0]?.trim()
    if (!response.ok || !type?.startsWith("image/")) {
      await response.body?.cancel()
      // A server's failure may pass: asked again.
      return response.status >= 500 ? undefined : null
    }
    const parts: Uint8Array[] = []
    let size = 0
    for await (const part of response.body ?? []) {
      size += part.length
      if (size > ICON_MOST) return null
      parts.push(part)
    }
    return `data:${type};base64,${Buffer.concat(parts).toString("base64")}`
  } catch {
    return undefined
  }
}
