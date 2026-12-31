/** What of the keys and the pointer the Banda menu heeds. */

/** Whether a key is pressed with none held. */
export const bare = (event: React.KeyboardEvent) =>
  !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey

/** Stops the second click of a double click, which would land on what the
 * first led to. */
export const onlyOnce = (event: React.MouseEvent) => {
  if (event.detail > 1) event.stopPropagation()
}

/** Whether the pointer itself moved: the browser says a move too as the rows
 * change under one at rest. */
export const moved = ({ nativeEvent }: React.MouseEvent) =>
  nativeEvent.movementX !== 0 || nativeEvent.movementY !== 0
