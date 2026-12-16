/** Swallows the click a release makes, once: a drag's, not what it ends
 * on. A drag that ended before its release, as by Esc, is not `released`
 * yet: then the click comes as the Person lets go, and none comes if the
 * system takes the pointer. */
export function swallowClick(released = true) {
  window.addEventListener("click", swallow, true)
  const end = () =>
    setTimeout(() => window.removeEventListener("click", swallow, true))
  if (released) end()
  else
    for (const name of ["pointerup", "pointercancel"] as const)
      window.addEventListener(name, end, { once: true, capture: true })
}

function swallow(event: Event) {
  event.stopPropagation()
  event.preventDefault()
}
