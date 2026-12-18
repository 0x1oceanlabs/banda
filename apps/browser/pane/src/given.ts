/**
 * Files of the Person's own device given a page in a machine's tab
 * (#3618): a picture they paste there, a file they drop from their file
 * manager. No page of another machine reads this device, so the window
 * reads each file a piece at a time and gives each piece to the tab's
 * engine (`browser.put_file`), which keeps it in a folder of the tab's
 * own, and whose watch says it (`watching.ts`); an input then gives
 * the page the file by its job.
 */
import { type Engine, newId, PIECE, type ProjectId } from "@banda/contract"
import { base64Of, dataUrl } from "@banda/ui/lib/files"

/** Gives `files` to the machine's tab `tab`, each in its pieces in their
 * order: answers their jobs, by which an input gives the page them. The
 * first refusal, in the engine's words, ends it, and so does `signal`:
 * then what it gave goes back, as no input gives the page any (#3678). */
export async function give(
  engine: Engine,
  project: ProjectId,
  tab: number,
  files: readonly File[],
  signal?: AbortSignal
): Promise<string[]> {
  const jobs: string[] = []
  // It goes now or not at all: a file given late has no input to go to.
  const once = { once: true }
  try {
    for (const file of files) {
      const job = newId()
      jobs.push(job)
      // An empty file is one empty piece.
      for (let at = 0; at === 0 || at < file.size; at += PIECE) {
        signal?.throwIfAborted()
        const data = base64Of(await dataUrl(file.slice(at, at + PIECE)))
        const last = at + PIECE >= file.size
        const put = { tab, job, name: file.name, at, data, last }
        await engine.commandAt("browser.put_file", put, project, newId(), once)
      }
    }
    return jobs
  } catch (error) {
    // Sent again once the engine is back, and waited for by no one: where
    // it is not taken back, the tab's close frees them.
    const take = { tab, jobs }
    void engine
      .commandAt("browser.take_files", take, project, newId())
      .catch(() => undefined)
    throw error
  }
}
