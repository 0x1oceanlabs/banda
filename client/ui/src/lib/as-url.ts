/** `address` as a URL, or null where it is none: `URL.parse`, which
 * Safari has from 18 alone (#5542). */
export function asUrl(address: string): URL | null {
  try {
    return new URL(address)
  } catch {
    return null
  }
}
