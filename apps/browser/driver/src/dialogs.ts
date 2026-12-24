/**
 * A tab's page dialog, as the hands meet it (ADR 0060): one is open at
 * most, it stops its page until it is answered, and an answer names it
 * by its ID. Whoever holds the page says which is open: the window from
 * Electron's native edge, the driver from Playwright's (`held`).
 */
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import type { Chooser, Dialog } from "@banda/contract/browser"
import type { CDPSession, Page } from "playwright-core"
import { raced } from "./hands"
import { onMachine } from "./input"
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

/** How long a page may take to open a file chooser once an Agent pressed
 * its upload button. */
const OPENING = 5_000
/** How long a page has to say what its file field takes: less than the
 * engine waits for a Person's input (`LISTING`, lib.rs), so files they
 * hear were not given go to no page later. */
const FIELD = 5_000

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

/** `work`, unless the page opens one of `dialogs` first: a dialog stops
 * its page, and what waits on the page with it, so the dialog is then
 * the answer. */
export async function unlessDialog<A>(
  dialogs: Dialogs,
  work: () => Promise<A>
): Promise<{ done: A } | { dialog: Dialog }> {
  const now = dialogs.current()
  if (now) return { dialog: now }
  const watch = dialogs.watch()
  try {
    const working = work().then((done) => ({ done }))
    working.catch(() => {})
    return await Promise.race([
      working,
      watch.opened.then((dialog) => ({ dialog })),
    ])
  } finally {
    watch.stop()
  }
}

/** The dialogs of `page`, held for an answer as Playwright tells of
 * them: it dismisses one that nothing listens for. Its file chooser, as
 * `session` tells of it, waits for files while a Person watches it
 * (`hold`), a new one in its place, or goes to the Agent that gives it
 * files (`give`); else it is cancelled as it opens. `byPerson` says
 * whether one that opens now is of a Person's act: while they answer
 * one, no other opens, as beside a system's own (#5425). */
export function held(
  page: Page,
  session: () => Promise<CDPSession>,
  byPerson: () => boolean
): Heard & {
  /** Answers the dialog `id`: accepted with `text`, or the prompt's own
   * when none, or dismissed. */
  answer(id: string, accept: boolean, text?: string): Promise<void>
  /** Answers the file chooser `id` with `files`, paths of this machine,
   * or cancels it with none. */
  choose(id: string, files: readonly string[], cut?: AbortSignal): Promise<void>
  /** Gives `files`, paths of this machine, to the file chooser the page
   * opens once `press` says its press is `sent`, for an Agent (#4998): no
   * Person sees that one. One that opens before, or of a Person's act
   * (`byPerson`), is not the Agent's. `giving` is told before the page
   * may hold the files: not told, none opened in time. Refused while a
   * Person answers one they opened, or once one of theirs opens as this
   * waits. */
  give(
    files: readonly string[],
    how: {
      press: (cut: AbortSignal, sent: () => void) => Promise<void>
      giving: () => void
      cut: AbortSignal
    }
  ): Promise<void>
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
  type Open = {
    chooser: Chooser
    /** Whether a Person opened it. */
    theirs: boolean
    node: number
    frame: string
    cdp: CDPSession
  }
  let choosing: Open | undefined
  /** Takes the next chooser the page opens, for the Agent that gives it
   * files. */
  let taking:
    | {
        sent: boolean
        take: (open: Open) => void
        refuse: (why: Refusal) => void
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
  const dialogs: Dialogs = {
    current: () => pending?.dialog ?? null,
    watch: () => {
      let stop = () => {}
      const opened = new Promise<Dialog>((resolve) => {
        stop = changed((dialog) => dialog && resolve(dialog))
      })
      return { opened, stop }
    },
  }
  const tell = () => {
    for (const heard of hearing) heard(pending?.dialog ?? null)
  }
  const unchoose = () => {
    if (!choosing) return
    choosing = undefined
    tell()
  }
  /** Calls `declared`, a function's text, on the field of an open
   * chooser, and answers what it answers. */
  const inField = async ({ cdp, node }: Open, declared: string) => {
    const { object } = await cdp.send("DOM.resolveNode", {
      backendNodeId: node,
    })
    const { result } = await cdp.send("Runtime.callFunctionOn", {
      objectId: object.objectId,
      functionDeclaration: declared,
      returnByValue: true,
    })
    return result.value as unknown
  }
  /** Cancels `open`, as a Person's Cancel does. */
  const cancel = async (open: Open) => void (await inField(open, CANCEL))
  /** Whether its field takes a folder, and drops a file it is set. */
  const ofFolder = (open: Open) =>
    inField(open, "function () { return this.webkitdirectory }").catch(() => {
      // One whose field is gone waits for no files any more.
      if (choosing === open) unchoose()
      throw gone("conflict")
    })
  /** Whether the page's choosers are held for an answer now. */
  let hears = false
  /** Hears of the page's choosers on its session, from the
   * first who needs them. */
  const listen = async () => {
    const cdp = await session()
    cdp.on("Page.fileChooserOpened", ({ frameId, mode, backendNodeId }) => {
      // One of no input, as `showOpenFilePicker`'s, takes none.
      if (backendNodeId === undefined) return
      const chooser = { id: randomUUID(), multiple: mode === "selectMultiple" }
      const theirs = byPerson()
      const open = { chooser, theirs, node: backendNodeId, frame: frameId, cdp }
      const given = taking?.sent && !theirs ? taking : undefined
      if (taking?.sent && theirs)
        taking.refuse(
          new Refusal({
            message:
              "Your Person acted in the page meanwhile, and its file chooser is theirs to answer: no file was given. Try again in a while.",
          })
        )
      // None takes one that opens as an Agent's own is given its files.
      if (!given && !holds) {
        // Chromium cancelled it itself, unless it was told to hold it.
        if (hears) void cancel(open).catch(() => {})
        return
      }
      const was = choosing
      // Theirs stays, also where the page took its field out since: sites
      // make one for a press, remove it as it opens and read it still.
      if (was?.theirs) {
        if (was.node !== open.node || was.frame !== open.frame)
          return void cancel(open).catch(() => {})
        // The field they answer, opened again: it may take others now.
        was.chooser = { ...was.chooser, multiple: chooser.multiple }
        return tell()
      }
      unchoose()
      const cleared = was && cancel(was).catch(() => {})
      if (given) {
        taking = undefined
        return void Promise.resolve(cleared).then(() => given.take(open))
      }
      choosing = open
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
  /** Intercepts the page's file choosers: held while a Person watches
   * or an Agent gives one files, else cancelled as they open, as nothing
   * listens for them. */
  const arm = async () => {
    const hear = holds || !!taking
    const cdp = hear
      ? await (listening ??= listen().catch((error: unknown) => {
          // One that did not listen is asked again.
          listening = undefined
          throw error
        }))
      : await session()
    await cdp.send("Page.setInterceptFileChooserDialog", {
      enabled: true,
      cancel: !hear,
    })
    hears = hear
  }
  /** Refuses `files` that `open` does not take: more than one, or any
   * where it takes a folder. */
  const fits = async (files: readonly string[], open: Open) => {
    const folder = await ofFolder(open)
    if (files.length > 1 && !open.chooser.multiple)
      throw new Refusal({
        code: "invalid",
        message: "The page takes one file there.",
      })
    if (folder)
      throw new Refusal({
        code: "invalid",
        message: "The page takes a folder there, not files.",
      })
  }
  const gone = (code: "conflict" | "may_have_run") =>
    new Refusal({
      code,
      message: "The page's file field is gone. Open its chooser again.",
    })
  /** Sets `files` in the field of `open`. */
  const set = async ({ cdp, node }: Open, files: readonly string[]) => {
    try {
      await cdp.send("DOM.setFileInputFiles", {
        files: [...files],
        backendNodeId: node,
      })
    } catch {
      // The field may hold the files all the same: they stay (#4214).
      throw gone("may_have_run")
    }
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
    ...dialogs,
    chooser: () => choosing?.chooser ?? null,
    changed,
    answer: async (id, accept, text) => {
      const refusal = unanswerable(pending?.dialog ?? null, id, accept, text)
      if (refusal) throw refusal
      const was = pending!
      pending = undefined
      tell()
      await was.reply(accept, text ?? was.dialog.default_prompt)
    },
    // What it refuses before the field holds the files, it says as
    // `conflict`, `invalid` or `not_found`, and the engine takes back
    // those given the tab then (#4214); after, `may_have_run`.
    choose: async (id, files, cut) => {
      const conflict = (message: string) =>
        new Refusal({ code: "conflict", message })
      const open = () => {
        if (choosing?.chooser.id === id) return choosing
        throw conflict("The page's file chooser was answered already.")
      }
      if (!files.length) {
        const cancelled = cancel(open()).catch(() => {
          throw gone("conflict")
        })
        unchoose()
        cancelled.catch(() => {})
        // One a dialog stops hears of it as it goes on.
        await unlessDialog(dialogs, () => cancelled)
        return
      }
      open()
      await onMachine(files)
      const late = AbortSignal.timeout(FIELD)
      const asked = await unlessDialog(dialogs, () =>
        raced(fits(files, open()), late)
      ).catch((error: unknown) => {
        throw error === late.reason
          ? conflict("The page is busy: give it the files again in a while.")
          : error
      })
      if ("dialog" in asked)
        throw conflict("The page waits for its dialog: answer that first.")
      cut?.throwIfAborted()
      // Answered once: the chooser goes as the answer does.
      const was = open()
      unchoose()
      await set(was, files)
    },
    // An Agent's acts in a tab come one after another: one gives at once.
    give: async (files, { press, giving, cut }) => {
      let take: (open: Open) => void = () => {}
      let refuse: (why: Refusal) => void = () => {}
      const opened = new Promise<Open>((took, refused) => {
        take = took
        refuse = refused
      })
      const own = { sent: false, take, refuse }
      taking = own
      /** Ends the press where it was not sent, and the wait after it. */
      const over = new AbortController()
      const until = AbortSignal.any([cut, over.signal])
      let open: Open | void = undefined
      try {
        await arm()
        cut.throwIfAborted()
        const pressed = press(until, () => {
          if (choosing?.theirs)
            throw new Refusal({
              message:
                "Your Person chooses a file for this page now: nothing was pressed and no file was given. Try again in a while.",
            })
          own.sent = true
        }).then(() => sleep(OPENING, undefined, { signal: until }))
        open = await raced(Promise.race([opened, pressed]), cut)
        over.abort()
        if (!open) return
        try {
          await fits(files, open)
          cut.throwIfAborted()
        } catch (error) {
          await cancel(open).catch(() => {})
          throw error
        }
        giving()
        await set(open, files)
      } finally {
        over.abort()
        // The next one's may have begun, where this one was cut.
        if (taking === own) taking = undefined
        // One handed over too late is no one's: the page hears so.
        if (!open) void opened.then(cancel).catch(() => {})
        await arm().catch(() => {})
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
