/**
 * What the window kept under an old name moves to the new one, once,
 * before anything reads it: Bandaso is Banda now.
 */

const BANDASO = "bandaso."

// No window, as in a test: nothing kept to move.
if (typeof window !== "undefined") {
  for (const from of Object.keys(localStorage)) {
    if (!from.startsWith(BANDASO)) continue
    const to = `banda.${from.slice(BANDASO.length)}`
    const value = localStorage.getItem(from)
    if (value !== null && localStorage.getItem(to) === null)
      localStorage.setItem(to, value)
    localStorage.removeItem(from)
  }
}
