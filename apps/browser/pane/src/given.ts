/**
 * Files of the Person's own device given a page in a machine's tab
 * (#3618): a picture they paste there, a file they drop from their file
 * manager. No page of another machine reads this device, so the window
 * reads each file a piece at a time and gives each piece to the tab's
 * engine (`browser.put_file`), which keeps it in a folder of the tab's
 * own; a drop or a paste then gives the page the file by its job.
 */
import { type Engine, newId, type ProjectId } from "@banda/contract"
import { base64Of, dataUrl } from "@banda/ui/lib/files"

/** The most bytes of a file one piece carries, as the engine takes it. */
const PIECE = 512 * 1024

/** A file given a tab: its name, and its whole path on the tab's
 * machine. */
export type GivenFile = { name: string; path: string }

/** Gives `files` to the machine's tab `tab`, each in its pieces in their
 * order, `onLanded` hearing where each landed: answers their jobs, by
 * which an input gives the page them. The first refusal, in the engine's
 * words, ends it. */
export async function give(
  engine: Engine,
  project: ProjectId,
  tab: number,
  files: readonly File[],
  onLanded: (file: GivenFile) => void
): Promise<string[]> {
  const jobs = []
  for (const file of files) {
    const job = newId()
    let path = ""
    // An empty file is one empty piece.
    for (let at = 0; at === 0 || at < file.size; at += PIECE) {
      const data = base64Of(await dataUrl(file.slice(at, at + PIECE)))
      const { answer } = await engine.commandAt(
        "browser.put_file",
        { tab, job, name: file.name, at, data },
        project,
        newId(),
        // It goes now or not at all: a file given late has no drop or
        // paste to go to.
        { once: true }
      )
      path = answer
    }
    onLanded({ name: file.name, path })
    jobs.push(job)
  }
  return jobs
}
