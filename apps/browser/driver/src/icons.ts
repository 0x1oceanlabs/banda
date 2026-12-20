/**
 * A machine's tab's page icon, as the list of its tabs says it (#4343):
 * the image at an address its page names, as a `data:` address. It is
 * fetched from the driver with no cookie, only over http(s), and its size
 * is capped as it is read. What each address gave is kept, by address,
 * for the tabs that name it after: an answer that was no icon too, but
 * not one that did not come, which the next load asks again. What makes
 * an answer an icon, `readIcon`, a window's tab reads its own with too.
 */

/** The most an icon may weigh: a larger one is none, as it goes with each
 * list of the tabs. */
export const ICON_MOST = 16 * 1024

/** How long one address may take to answer. */
const ICONING = 5_000

/** The most addresses whose answer is kept: the latest. */
const KEPT = 64

/** What each address gave: its icon, or `null` where it was none. */
const kept = new Map<string, string | null>()

/** The icon at `from`, as a `data:` address: none where it is no image,
 * weighs more than `ICON_MOST`, or did not answer. */
export async function iconAt(from: string): Promise<string | undefined> {
  const get = (url: string, signal: AbortSignal) => fetch(url, { signal })
  // Only an address fetched is kept: one a page writes in itself is its own.
  if (!/^https?:/i.test(from))
    return (await readIcon(from, get, ICON_MOST)) ?? undefined
  if (kept.has(from)) return kept.get(from) ?? undefined
  const icon = await readIcon(from, get, ICON_MOST)
  if (icon === undefined) return undefined
  kept.delete(from)
  kept.set(from, icon)
  if (kept.size > KEPT) kept.delete(kept.keys().next().value!)
  return icon ?? undefined
}

/**
 * The icon a page names at `from`, as a `data:` address, of `most` bytes
 * at most: a window's tab and a machine's read it so, each with its own
 * `get` and cap (#4348). One a page writes in itself is as long as one
 * of `most` fetched; one fetched, over http(s) alone, is an image whose
 * size is capped as it is read, within `ICONING`. `null` where it is
 * none; `undefined` where it did not answer, or its server failed, which
 * may pass.
 */
export async function readIcon(
  from: string,
  get: (url: string, signal: AbortSignal) => Promise<Response>,
  most: number
): Promise<string | null | undefined> {
  if (from.startsWith("data:"))
    return from.startsWith("data:image/") &&
      from.length <= Math.ceil((most * 4) / 3) + 64
      ? from
      : null
  if (!/^https?:/i.test(from)) return null
  try {
    const response = await get(from, AbortSignal.timeout(ICONING))
    const type = response.headers.get("content-type")?.split(";")[0]?.trim()
    if (!response.ok || !type?.startsWith("image/")) {
      await response.body?.cancel()
      return response.status >= 500 ? undefined : null
    }
    const parts: Uint8Array[] = []
    let size = 0
    for await (const part of response.body ?? []) {
      size += part.length
      if (size > most) return null
      parts.push(part)
    }
    return `data:${type};base64,${Buffer.concat(parts).toString("base64")}`
  } catch {
    return undefined
  }
}
