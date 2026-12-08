/**
 * An AppImage puts itself in the desktop's list of apps (ADR 0033, step
 * 2). It is one file, anywhere, with no installer: on each start it copies
 * the entry and icon packed inside it to where the desktop looks, with the
 * entry pointing at where the file is now, so one moved, renamed or updated
 * is listed again on its next start. Elsewhere it does nothing.
 *
 * On Windows Banda Local, which no installer lists, makes its own shortcut
 * in the Start menu, which carries its app ID: Windows shows no notice of
 * an app without one (ADR 0090, decision 7).
 *
 * On Linux Banda and Banda Dev each put their own command among the
 * Person's, `~/.local/bin/banda` and `~/.local/bin/banda-dev` (ADR 0141,
 * decision 4): a script that runs the newest engine the app keeps, and
 * answers to no other name. Banda knows the file it wrote by a line in
 * it, and never writes over another.
 *
 * On Omarchy Banda and Banda Dev each put the template of their icon in
 * the Person's part of Omarchy's set (`~/.config/omarchy/icons/papercraft`),
 * which Omarchy draws in the theme's colours, as its own apps' icons. It
 * knows the file it wrote by its description, and never writes over another.
 */
import { existsSync, lstatSync, readFileSync } from "node:fs"
import { homedir } from "node:os"
import { join, win32 } from "node:path"
import { writeWhole } from "@banda/desktop-kit"
import { app, shell, type ShortcutDetails } from "electron"
import { CHANNELS, channel, DESCRIPTION } from "./channel"
import { launch } from "./editors"

/** The packed entry, starting the AppImage at `image` (the spec's quoting). */
export function entryText(packed: string, image: string): string {
  const quoted = `"${image.replace(/["`$\\]/g, (c) => `\\${c}`)}"`
  return packed.replace(/^Exec=.*$/m, `Exec=${quoted} %U\nTryExec=${image}`)
}

/** `to` holds `bytes`, written only when it held something else. */
function keep(to: string, bytes: Buffer): void {
  if (!existsSync(to) || !readFileSync(to).equals(bytes)) writeWhole(to, bytes)
}

/** Where the desktop looks for apps' entries and icons. */
const dataHome = () =>
  process.env.XDG_DATA_HOME || join(homedir(), ".local", "share")

/** This Banda's entry among the desktop's apps. */
const entryAt = () =>
  join(dataHome(), "applications", `${channel.folder}.desktop`)

/** Banda Local's shortcut on Windows: in the Start menu under Electron's
 * `appData`, starting this Electron on the checkout's window at `window`,
 * under its app ID. */
export function shortcutOf(
  appData: string,
  electron: string,
  window: string
): { path: string; link: ShortcutDetails } {
  return {
    path: win32.join(
      appData,
      "Microsoft",
      "Windows",
      "Start Menu",
      "Programs",
      `${channel.name}.lnk`
    ),
    link: {
      target: electron,
      args: `"${window}"`,
      description: DESCRIPTION,
      appUserModelId: channel.appId,
    },
  }
}

/** Makes Banda Local's shortcut, or makes it again when it names another
 * Electron, checkout or app ID; on Windows only, once the app is ready, as
 * the shell's calls need it. A Banda an installer put there has its own. */
export function listShortcut(): void {
  if (process.platform !== "win32" || channel !== CHANNELS.local) return
  const { path, link } = shortcutOf(
    app.getPath("appData"),
    process.execPath,
    app.getAppPath()
  )
  let made: ShortcutDetails | undefined
  try {
    made = shell.readShortcutLink(path)
  } catch {
    // None yet.
  }
  const same =
    made?.target === link.target &&
    made.args === link.args &&
    made.appUserModelId === link.appUserModelId
  // `create` makes it, or writes it over the one there.
  if (!same && !shell.writeShortcutLink(path, "create", link))
    console.warn(`Banda could not make its shortcut at ${path}`)
}

/** Lists this AppImage among the desktop's apps, or the one at `image`
 * that an update moved in (ADR 0041, decision 3); it never stops the
 * start. */
export function listApp(image = process.env.APPIMAGE): void {
  const inside = process.env.APPDIR
  if (!image || !inside) return
  try {
    const data = dataHome()
    const name = channel.folder
    const packed = readFileSync(join(inside, `${name}.desktop`), "utf8")
    const entry = Buffer.from(entryText(packed, image))
    keep(entryAt(), entry)
    const icon = `icons/hicolor/512x512/apps/${name}.png`
    keep(join(data, icon), readFileSync(join(inside, "usr/share", icon)))
  } catch (error) {
    console.warn("Banda could not list itself among the desktop's apps:", error)
  }
}

/** The AppImage this Banda's entry starts: the last one that started, or
 * that an update moved in; none without an entry. */
export function listedImage(): string | undefined {
  try {
    return /^TryExec=(.+)$/m.exec(readFileSync(entryAt(), "utf8"))?.[1]
  } catch {
    return undefined
  }
}

/** What a command says of its Banda: its name, folder and app ID. */
type Own = Pick<typeof channel, "name" | "folder" | "appId">

/** The line by which the Banda of `appId` knows a command it wrote. */
const ownLine = (appId: string) =>
  `# ${appId} wrote this file and writes it again: a change here is lost.`

/**
 * The command of the Banda `own`, which keeps its engines in `copies`
 * (program.ts): it runs the newest of them, as another machine's window
 * finds it (routes.ts), and refuses under another name, as a link to it
 * has: `banda` is never Banda Dev.
 *
 * Inside a Banda it runs that Banda's program, which the engine names in
 * `BANDA_BIN` to all it starts (the kernel's `BANDA_VARIABLE`): under the
 * name `banda`, whichever Banda that is, so `banda` is the Banda one is
 * in even where a shell's rc file put `~/.local/bin` first again; and
 * under its own name where that Banda is its own, one of `copies`, so it
 * is the copy the engine runs and not a newer one. Under its own name in
 * another Banda it stays its own. A shell may outlive the copy it was
 * started in, as one in tmux does: then it is the newest copy that Banda
 * keeps, and where there is none, `banda` refuses and is no other Banda.
 */
function commandText(own: Own, copies: string): string {
  const kept = `'${copies.replaceAll("'", `'\\''`)}'`
  return `#!/bin/sh
# ${own.name}'s command, ${own.folder} (ADR 0141, decision 4).
${ownLine(own.appId)}
newest() { ls -1d "$1"/*/banda 2>/dev/null | sort -V | tail -n 1; }
here=\${BANDA_BIN-}
case $here in
  "") ;;
  ${kept}/*) [ -x "$here" ] && exec "$here" "$@" ;;
  *)
    if [ "\${0##*/}" = banda ]; then
      [ -x "$here" ] && exec "$here" "$@"
      case $here in */engine/*/banda) b=$(newest "\${here%/*/*}") ;; *) b= ;; esac
      [ -x "$b" ] && exec "$b" "$@"
      echo "banda: this shell was started in the Banda at $here, which is gone. Open a new terminal, or unset BANDA_BIN." >&2
      exit 127
    fi
    ;;
esac
if [ "\${0##*/}" != ${own.folder} ]; then
  echo "\${0##*/}: $0 leads to ${own.name}'s command, which is ${own.folder}. Remove it." >&2
  exit 64
fi
b=$(newest ${kept})
if [ ! -x "$b" ]; then
  echo "${own.folder}: ${own.name} keeps no engine yet: open ${own.name} once." >&2
  exit 127
fi
exec "$b" "$@"
`
}

/**
 * Puts the command of `own` in `bin`, or writes it again when it is its
 * own and says something else, or no longer runs. A file there that it did not write, a link
 * or a folder stays as it is. Returns why the command is not there, or
 * nothing when it is.
 */
export function putCommand(
  copies: string,
  bin: string,
  own: Own = channel
): string | undefined {
  const file = join(bin, own.folder)
  const text = commandText(own, copies)
  try {
    const there = lstatSync(file, { throwIfNoEntry: false })
    if (there) {
      const has = there.isFile() ? readFileSync(file, "utf8") : undefined
      if (!has?.split("\n").includes(ownLine(own.appId)))
        return `${file} is not ${own.name}'s own. Remove it, and ${own.name} puts its command there as it next starts.`
      if (has === text && there.mode & 0o100) return undefined
    }
    writeWhole(file, text, 0o755)
    return undefined
  } catch (error) {
    return `${file}: ${error instanceof Error ? error.message : String(error)}`
  }
}

/** Puts this Banda's command among the Person's, on Linux, when it keeps
 * its engines in `copies`: Banda's and Banda Dev's, never a checkout's,
 * nor one a package manager owns. Not with `BANDA_DATA` either, which
 * moves the folders the command would act on, as a test does. It never
 * stops the start. */
function listCommand(copies: string | undefined): void {
  if (process.platform !== "linux" || channel === CHANNELS.local) return
  if (!copies || process.env.BANDA_DATA) return
  const why = putCommand(copies, join(homedir(), ".local", "bin"))
  if (why) console.warn(`${channel.name} did not put its command: ${why}`)
}

/** What `file` holds, or nothing where there is none. */
function readOr(file: string): string | undefined {
  try {
    return readFileSync(file, "utf8")
  } catch {
    return undefined
  }
}

/** Puts the template of this Banda's icon in Omarchy's set at `set`, or
 * writes it again when it is its own and says something else: true when
 * it wrote it. A file there that it did not write stays as it is, and a
 * set cloned with git is its author's and stays whole. */
export function putOmarchyIcon(
  set: string,
  template: string,
  own: Own = channel
): boolean {
  if (existsSync(join(set, ".git"))) return false
  const file = join(set, `${own.folder}.svg.tpl`)
  const there = readOr(file)
  if (there === template) return false
  if (there !== undefined && !there.includes(ownIcon(own.name))) return false
  writeWhole(file, template)
  return true
}

/** The words by which the template of `name`'s icon is known as its own,
 * in its description (icons/draw.mjs). */
export const ownIcon = (name: string) =>
  `${name} writes this file again as it starts.`

/**
 * Puts this Banda's icon in Omarchy's papercraft set, where Omarchy is:
 * Banda's and Banda Dev's, not with `BANDA_DATA`, as a test does. Omarchy
 * draws it again, in the set in use, once it changed or while it is not
 * drawn. Omarchy's own sets are where `OMARCHY_PATH` says, which a window
 * started outside Omarchy's session lacks: without it Omarchy would take
 * every other icon it drew away. It never stops the start.
 */
function listOmarchyIcon(): void {
  if (process.platform !== "linux" || channel === CHANNELS.local) return
  if (process.env.BANDA_DATA) return
  const now = join(homedir(), ".local", "state", "omarchy", "current")
  if (!existsSync(now)) return
  const template = readOr(
    join(import.meta.dirname, "omarchy", `${channel.folder}.svg.tpl`)
  )
  if (!template) return
  try {
    const set = join(homedir(), ".config", "omarchy", "icons", "papercraft")
    const wrote = putOmarchyIcon(set, template)
    if (!wrote && existsSync(join(now, "icons", `${channel.folder}.svg`)))
      return
    launch("omarchy-theme-set-icons", [], {
      OMARCHY_PATH: process.env.OMARCHY_PATH || "/usr/share/omarchy",
    }).catch((error: unknown) =>
      console.warn("Omarchy did not draw Banda's icon:", error)
    )
  } catch (error) {
    console.warn("Banda could not put its icon in Omarchy's set:", error)
  }
}

/** What this Banda puts where its system looks, as it starts: its entry
 * among the desktop's apps, its icon in Omarchy's set, and its command
 * among the Person's. */
export function listOwn(copies: string | undefined): void {
  listApp()
  listOmarchyIcon()
  listCommand(copies)
}
