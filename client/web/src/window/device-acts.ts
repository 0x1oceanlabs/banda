/**
 * The window's acts on this device, as Show in folder and Paste, and what
 * a device that cannot do one says instead: a browser tab at a door opens
 * nothing in the system's apps, and pastes by its own keys alone (ADR
 * 0063, decision 3). The router refuses them there (`Act.unable`), so no
 * Pane or menu offers a control that does nothing.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Args, Cap } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"
import { fileMint } from "@banda/ui/hooks/use-file-url"
import { nameAndFolder } from "@banda/ui/lib/paths"
import { device } from "../boot"
import { refused } from "../tiling/mount"

/** What a device must have for an act, and what one without it says. The
 * desktop alone draws a `webview`, and it alone pastes for the page: a
 * stand-in, as no capability says "pastes" (ADR 0082, decision 12). */
const NEEDS: Readonly<Record<string, readonly [Cap, string]>> = {
  "file.outside": [
    "open_outside",
    "Only Banda's app opens a file outside Banda",
  ],
  "file.folder": [
    "open_outside",
    "Only Banda's app opens a file outside Banda",
  ],
  "edit.paste": ["webview", "Paste with the keyboard here"],
  "edit.paste-plain": ["webview", "Paste with the keyboard here"],
}

/** Why this device does not run the act `id`; none where it does. */
export function unableOf(id: string): (() => string | undefined) | undefined {
  const needs = NEEDS[id]
  if (!needs) return undefined
  const [cap, words] = needs
  return () => (device.has(cap) ? undefined : words)
}

/** Does `then` with the device file `args` name, if it is there still,
 * for what reaches this device's disk alone; a toast
 * says when it has gone since its link was drawn (ADR 0063, decision 2).
 */
export function presentHere(
  args: Args | undefined,
  then: (file: string) => void
) {
  const file = args?.file
  if (typeof file !== "string") return
  void device.files.exists(file)?.then((there) => {
    if (there) then(file)
    else toast.warning(`No such file: ${file}`)
  })
}

/** A toast of why a file act was not done, in its machine's words. */
export function notDone(failure: unknown) {
  const said = failure instanceof Error ? failure.message : String(failure)
  refused({ runs: false, why: said, said })
}

/**
 * Saves a copy of `file`, of `project`, on this device (`file.save-copy`):
 * the Project's machine gives a token for its bytes, and the device fetches
 * them once the Person picked where. A machine away is said at once.
 */
export function saveCopy(file: string, project: ProjectId, session: Engine) {
  const { name } = nameAndFolder(file)
  const mint = fileMint(session, project)
  void (mint?.(file) ?? Promise.resolve(null))
    .then((url) => {
      if (url === null) throw new Error(`${name} was not saved.`)
      return device.files.save(url, name)
    })
    .then((saved) => {
      if (saved === "saved") toast.success(`Saved a copy of ${name}`)
      else if (saved === "downloading") toast(`Downloading ${name}`)
      else if (saved === "away")
        notDone(`${name} was not saved: its machine went away.`)
    }, notDone)
}
