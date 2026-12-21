/** The desktop's dialogs: the Person's yes or no, a folder they pick, and
 * where they save a copy. */
import { basename, join } from "node:path"
import { Effect } from "effect"
import { app, type BrowserWindow, dialog } from "electron"

/** What a yes or no asks, and the words of its two buttons. */
export type Ask = { message: string; detail: string; yes: string; no: string }

/** Asks the Person `ask`, over `window` when there is one; no is the
 * default, and what a window that closes meanwhile answers: on Linux its
 * question would stay, over nothing (#4902). */
export const confirm = (window: BrowserWindow | null, ask: Ask) =>
  Effect.promise(async () => {
    const gone = new AbortController()
    const close = () => gone.abort()
    const options = {
      type: "question" as const,
      message: ask.message,
      detail: ask.detail,
      buttons: [ask.yes, ask.no],
      defaultId: 1,
      cancelId: 1,
      signal: gone.signal,
    }
    window?.once("closed", close)
    const { response } = window
      ? await dialog.showMessageBox(window, options)
      : await dialog.showMessageBox(options)
    window?.off("closed", close)
    return response === 0
  })

/** The folder the Person picks in the system's picker, over `window`,
 * opened at `at`, a whole path, or home; none if they cancel. On Hyprland
 * the desktop portal draws it. */
export const pickFolder = (window: BrowserWindow | null, at: string | null) =>
  Effect.promise(async () => {
    const options = {
      properties: ["openDirectory" as const, "createDirectory" as const],
      defaultPath: at ?? app.getPath("home"),
    }
    const { canceled, filePaths } = window
      ? await dialog.showOpenDialog(window, options)
      : await dialog.showOpenDialog(options)
    return canceled ? null : (filePaths[0] ?? null)
  })

/** The file the Person picks to save a copy as, in the system's save
 * dialog over `window`, offered as `name` in their Downloads; none if they
 * cancel. `name` is another machine's, so only its last part is offered,
 * and only the Person says where it goes. */
export const pickSave = (window: BrowserWindow | null, name: string) =>
  Effect.promise(async () => {
    const options = {
      defaultPath: join(app.getPath("downloads"), basename(name)),
    }
    const { canceled, filePath } = window
      ? await dialog.showSaveDialog(window, options)
      : await dialog.showSaveDialog(options)
    return canceled || !filePath ? null : filePath
  })
