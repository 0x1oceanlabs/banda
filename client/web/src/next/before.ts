/**
 * The Task before (#4264; #2742, the second-agent mock): which Task the
 * card showed before the one it shows, so `group.before` goes back to it
 * and, pressed again, forth, as Alt+Tab goes between the last two
 * windows. One that closed since is passed over for the one before it.
 * And the Task a link in a chat opened, whose head has the way back
 * until the Person leaves it: a link's `pane.follow` says the Pane it
 * went to in `cardFollows`, with a count, and the card sees a new count
 * as its lead turns to that Pane, `to`.
 * The card keeps it for the window's life (`Card.tsx`), in memory, and
 * puts the Task before on its element, where the action reads it
 * (`cardBefore`). Pure, so plain tests cover it.
 */

/** The lead the card shows, the one it showed before, the one a link
 * opened while the card shows it, and the links followed it saw last. */
export type Before = {
  now?: string
  before?: string
  linked?: string
  follows: number
}

/** `was` as the card draws `lead` now, where `stands` says an entry is
 * still on a workspace, `follows` how many links were followed so far
 * and `to` the lead when the last went to it: the same object while
 * nothing changed. */
export function nextBefore(
  was: Before,
  lead: string | undefined,
  stands: (entry: string) => boolean,
  { to, follows }: { to?: string; follows: number }
): Before {
  if (lead === undefined) return was
  // A link to the Task the card shows already is seen and spent.
  if (lead === was.now)
    return follows === was.follows ? was : { ...was, follows }
  const before = [was.now, was.before].find(
    (one) => one !== undefined && one !== lead && stands(one)
  )
  return {
    now: lead,
    ...(before !== undefined && { before }),
    ...(follows !== was.follows && to === lead && { linked: lead }),
    follows,
  }
}
