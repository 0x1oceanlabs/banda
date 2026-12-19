/** What a Copy puts on the clipboard: its text, and HTML where it has a
 * look of its own. */
export type Copied = { text: string; html?: string }

/** Puts `text` on the clipboard, as a menu's Copy does; the page may
 * write it, never read it. Nothing for no text, and resolved once done
 * or refused: a page without the focus may not write, which is no
 * problem to report. */
export async function copyText(text: string): Promise<void> {
  if (text) await navigator.clipboard.writeText(text).catch(() => undefined)
}

/** Puts what was copied on the clipboard, its HTML beside its text. */
export function copyRich({ text, html }: Copied): void {
  if (!html || typeof ClipboardItem === "undefined") return void copyText(text)
  void navigator.clipboard
    .write([
      new ClipboardItem({
        "text/plain": new Blob([text], { type: "text/plain" }),
        "text/html": new Blob([html], { type: "text/html" }),
      }),
    ])
    .catch(() => undefined)
}

/** Puts a picture on the clipboard as PNG, as a menu's Copy image does:
 * `png`, which may come after the click, as a canvas gives it. Fails
 * where the page may not write one. */
export function copyImage(png: Promise<Blob>): Promise<void> {
  if (typeof ClipboardItem === "undefined")
    return Promise.reject(new Error("This browser copies no picture."))
  return navigator.clipboard.write([new ClipboardItem({ "image/png": png })])
}
