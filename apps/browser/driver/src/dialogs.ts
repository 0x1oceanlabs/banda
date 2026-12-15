/**
 * A tab's page dialog, as the hands meet it (ADR 0060): one is open at
 * most, it stops its page until it is answered, and an answer names it
 * by its ID. Whoever holds the page says which is open: the window from
 * Electron's native edge, the driver from Playwright's (`held`).
 */
import { randomUUID } from "node:crypto"
import { stat } from "node:fs/promises"
import { basename } from "node:path"
import type { Chooser, Dialog } from "@banda/contract/browser"
import type { CDPSession, Page } from "playwright-core"
import { Refusal } from "./refusal"

/** The dialogs of one tab. */
export type Dialogs = {
  /** The dialog its page shows now. */
  current(): Dialog | null
  /** The next dialog its page opens, until `stop`. */
  watch(): { opened: Promise<Dialog>; stop: () => void }
}

/** The dialogs of a tab the driver holds, which its watchers hear of
 * (#3502), with the file chooser its page opened (#3559). */
export type Heard = Dialogs & {
  /** The file chooser its page opened, which waits for files. */
  chooser(): Chooser | null
  /** Hears the dialog its page shows, or `null`, each time it or the
   * chooser changes, until the call it answers. */
  changed(heard: (dialog: Dialog | null) => void): () => void
}

/** Whether `path` is a file this machine has, which may be read. */
const isFile = (path: string) =>
  stat(path).then(
    (found) => found.isFile(),
    () => false
  )

/** What cancels a page's file chooser in its input, as a Person's
 * Cancel does. */
const CANCEL =
  "function () { this.dispatchEvent(new Event('cancel', { bubbles: true })) }"

/** Why `open`, the dialog a tab shows now, is not answered as asked: it
 * is not the dialog `id` names, or `text` is given to other than a
 * prompt's accept. Nothing when it may be. */
export function unanswerable(
  open: Dialog | null,
  id: string,
  accept: boolean,
  text?: string
): Refusal | undefined {
  if (!open || open.id !== id)
    return new Refusal({
      code: "conflict",
      message:
        "That page dialog is no longer open. Take a new snapshot before answering.",
    })
  if (text !== undefined && (!accept || open.kind !== "prompt"))
    return new Refusal({
      code: "invalid",
      message: "Only accepting a prompt takes text.",
    })
}

/** The page waits for `dialog`, and does nothing else until it is
 * answered; `how` says what the Agent does first. */
export const waitsFor = (dialog: Dialog, how = "Answer it first.") =>
  new Refusal({
    code: "conflict",
    message: `The page waits for dialog ${dialog.id}. ${how}`,
  })

/** The dialogs of `page`, held for an answer as Playwright tells of
 * them: it dismisses one that nothing listens for. Its file chooser, as
 * `session` tells of it, waits for files while a Person watches it
 * (`hold`), a new one in its place; else it is cancelled as it opens. */
export function held(
  page: Page,
  session: () => Promise<CDPSession>
): Heard & {
  /** Answers the dialog `id`: accepted with `text`, or the prompt's own
   * when none, or dismissed. */
  answer(id: string, accept: boolean, text?: string): Promise<void>
  /** Answers the file chooser `id` with `files`, paths of this machine,
   * or cancels it with none. */
  choose(id: string, files: readonly string[]): Promise<void>
  /** Whether a Person watches, who answers a file chooser: once none
   * does, the one open is cancelled, and each after it as it opens. */
  hold(on: boolean): Promise<void>
} {
  let pending:
    | {
        dialog: Dialog
        reply: (accept: boolean, text: string) => Promise<void>
      }
    | undefined
  let choosing:
    | {
        chooser: Chooser
        node: number
        frame: string
        cdp: CDPSession
      }
    | undefined
  /** Whether a Person watches, who answers a chooser. */
  let holds = false
  /** The session that hears of the page's choosers, once one listens. */
  let listening: Promise<CDPSession> | undefined
  const hearing = new Set<(dialog: Dialog | null) => void>()
  const changed = (heard: (dialog: Dialog | null) => void) => {
    hearing.add(heard)
    return () => void hearing.delete(heard)
  }
  const tell = () => {
    for (const heard of hearing) heard(pending?.dialog ?? null)
  }
  const unchoose = () => {
    if (!choosing) return
    choosing = undefined
    tell()
  }
  /** Cancels `chooser`, as a Person's Cancel does. */
  const cancel = async ({ cdp, node }: NonNullable<typeof choosing>) => {
    const { object } = await cdp.send("DOM.resolveNode", {
      backendNodeId: node,
    })
    await cdp.send("Runtime.callFunctionOn", {
      objectId: object.objectId,
      functionDeclaration: CANCEL,
    })
  }
  /** Hears of the page's choosers on its session, from the first
   * Person who watches it. */
  const listen = async () => {
    const cdp = await session()
    cdp.on("Page.fileChooserOpened", ({ frameId, mode, backendNodeId }) => {
      // One of no input, as `showOpenFilePicker`'s, takes none.
      if (backendNodeId === undefined) return
      if (choosing) void cancel(choosing).catch(() => {})
      const chooser = { id: randomUUID(), multiple: mode === "selectMultiple" }
      choosing = { chooser, node: backendNodeId, frame: frameId, cdp }
      tell()
    })
    // A page left took its chooser with it; one that only moved within
    // its document, as a route of an app does, did not.
    const left = (frame: string, main: boolean) => {
      if (choosing && (main || frame === choosing.frame)) unchoose()
    }
    cdp.on("Page.frameNavigated", ({ frame }) =>
      left(frame.id, frame.parentId === undefined)
    )
    cdp.on("Page.frameDetached", ({ frameId }) => left(frameId, false))
    // Its events come to a session that enabled the page's domain.
    await cdp.send("Page.enable")
    return cdp
  }
  /** Intercepts the page's file choosers: held while a Person watches,
   * else cancelled as they open, as nothing listens for them. */
  const arm = async () => {
    const cdp = holds
      ? await (listening ??= listen().catch((error: unknown) => {
          // One that did not listen is asked again.
          listening = undefined
          throw error
        }))
      : await session()
    await cdp.send("Page.setInterceptFileChooserDialog", {
      enabled: true,
      cancel: !holds,
    })
  }
  // A tab that closed opens none.
  void arm().catch(() => {})
  page.on("dialog", (opened) => {
    // A page shows one dialog at a time: another is dismissed.
    if (pending) return void opened.dismiss().catch(() => {})
    const dialog: Dialog = {
      id: randomUUID(),
      kind: opened.type(),
      message: opened.message(),
      url: page.url(),
      default_prompt: opened.defaultValue(),
    }
    pending = {
      dialog,
      reply: (accept, text) =>
        accept
          ? opened.accept(dialog.kind === "prompt" ? text : undefined)
          : opened.dismiss(),
    }
    tell()
  })
  // A page that closed took its dialog with it.
  page.on("close", () => (pending = choosing = undefined))
  return {
    current: () => pending?.dialog ?? null,
    chooser: () => choosing?.chooser ?? null,
    watch: () => {
      let stop = () => {}
      const opened = new Promise<Dialog>((resolve) => {
        stop = changed((dialog) => dialog && resolve(dialog))
      })
      return { opened, stop }
    },
    changed,
    answer: async (id, accept, text) => {
      const refusal = unanswerable(pending?.dialog ?? null, id, accept, text)
      if (refusal) throw refusal
      const was = pending!
      pending = undefined
      tell()
      await was.reply(accept, text ?? was.dialog.default_prompt)
    },
    choose: async (id, files) => {
      const open = () => {
        if (choosing?.chooser.id === id) return choosing
        throw new Refusal({
          code: "conflict",
          message: "The page's file chooser was answered already.",
        })
      }
      if (files.length > 1 && !open().chooser.multiple)
        throw new Refusal({
          code: "invalid",
          message: "The page takes one file there.",
        })
      const found = await Promise.all(files.map(isFile))
      const missing = files.find((_, at) => !found[at])
      if (missing !== undefined)
        throw new Refusal({
          code: "not_found",
          message: `${basename(missing)} is no file on this machine.`,
        })
      // Answered once: the chooser goes as the answer does.
      const was = open()
      unchoose()
      try {
        if (!files.length) return await cancel(was)
        await was.cdp.send("DOM.setFileInputFiles", {
          files: [...files],
          backendNodeId: was.node,
        })
      } catch {
        throw new Refusal({
          code: "conflict",
          message: "The page's file field is gone. Open its chooser again.",
        })
      }
    },
    hold: async (on) => {
      if (holds === on) return
      holds = on
      const was = choosing
      if (!on && was) unchoose()
      await Promise.all([!on && was && cancel(was), arm()]).catch(() => {})
    },
  }
}
