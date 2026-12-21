/** A rem, in pixels: the root's size, as `[font] size` sets it. */
export function remInPx(): number {
  return parseFloat(getComputedStyle(document.documentElement).fontSize)
}
