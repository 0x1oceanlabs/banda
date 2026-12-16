/** Swallows the click a release makes, once: a drag's, not what it ends
 * on. A drag that ended before its release, as by Esc, is not `released`
 * yet: then the click comes as the Person lets go. */
export function swallowClick(released = true) {
  window.addEventListener("click", swallow, true)
  const end = () =>
    setTimeout(() => window.removeEventListener("click", swallow, true))
  if (released) end()
  else window.addEventListener("pointerup", end, { once: true, capture: true })
}

function swallow(event: Event) {
  event.stopPropagation()
  event.preventDefault()
}
