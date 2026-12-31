/**
 * What the Banda menu finds of the files module (ADR 0022, decision 4;
 * ADR 0073, decision 11): the focused Project's files that fit the words,
 * as `files.find` matches them. Enter opens one in `files.file`, at the
 * line typed after them, as `main.rs:42`; Tab also offers Quick Look over
 * the desk, to show it in Files, in its folder, and to add it to a
 * Thread's message. Quick open (Alt+P, the mod with P) shows them alone,
 * what was opened lately first before a word is typed.
 */
import { useEffect, useLayoutEffect, useMemo, useState } from "react"
import { copyText } from "@banda/ui/lib/clipboard"
import { named } from "@banda/ui/lib/file-links"
import type { Key } from "@banda/ui/lib/keys"
import { nameAndFolder } from "@banda/ui/lib/paths"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import {
  ArrowRightIcon,
  CopyIcon,
  EyeIcon,
  FileIcon,
  FolderIcon,
  PaperclipIcon,
} from "lucide-react"
import { openFile, peekFile } from "./FilePane"
import { fits } from "./fits"
import { openTree } from "./TreePane"

const OPEN: Key = { code: "Enter" }
/** How many files a search shows; alone, as quick open shows them. */
const SHOWN = 6
const ALONE = 20
/** How long the typing rests before the files are asked for, in ms. */
const WAIT = 80

/** The focused Project's files that fit the words. */
export const filesSource: Source = {
  id: "files.find",
  label: "Files",
  placeholder: "Search files",
  kind: "File",
  Find: FindFiles,
}

function FindFiles({ words: typed, at, found }: FindProps) {
  const { engine, project, folder, copy, entered, only } = at
  // `main.rs:42` finds `main.rs`, and opens it at line 42.
  const { path: words, line = null } = named(typed)
  const alone = only === filesSource.id
  const look = !entered && (words !== "" || alone) && folder !== undefined
  const [answer, setAnswer] = useState<Answer>()
  // Not looking, it lets go of the last answer: opened again, quick open
  // would show what an older search found before any word is typed, and
  // Enter would open it.
  if (!look && answer) setAnswer(undefined)
  useEffect(() => {
    if (!look) return
    let gone = false
    const timer = setTimeout(() => {
      engine
        .in(copy)
        .call("files.find", { query: words }, { project })
        .then(
          (found) =>
            gone ||
            setAnswer({
              project,
              copy,
              words,
              dir: found.dir,
              paths: found.paths,
            }),
          () => gone || setAnswer({ project, copy, words, paths: [] })
        )
    }, WAIT)
    return () => {
      gone = true
      clearTimeout(timer)
    }
  }, [engine, copy, project, words, look])
  // The paths found last stay while the next are asked for, those that
  // fit the words typed since: Enter opens the first one shown.
  const shown = useMemo(
    () =>
      !look || answer?.project !== project || answer.copy !== copy
        ? undefined
        : answer.words === words
          ? answer.paths
          : answer.paths.filter(fits(words)),
    [look, answer, project, copy, words]
  )
  // The folder they were found under: the Copy's, beside a Pane in one,
  // as the engine read it; else the Project's, as it is listed.
  const under = copy ? answer?.dir : folder
  const rows = useMemo(
    (): MenuRow[] =>
      (shown ?? []).slice(0, alone ? ALONE : SHOWN).map((path) => {
        const full = `${(under ?? "").replace(/\/$/, "")}/${path}`
        const { name, folder: inside } = nameAndFolder(path)
        const open: MenuRow["run"] = (window) =>
          openFile(window, full, line, project)
        const show: MenuRow["run"] = (window) =>
          openTree(
            window,
            {
              dir: nameAndFolder(full).folder ?? "/",
              selected: name,
              // The Copy's own Files, not the Project's.
              ...(copy && { copy }),
            },
            project,
            true
          )
        return {
          id: `files.file.${project}.${copy ? `${copy}.` : ""}${path}`,
          title: line ? `${name}:${line}` : name,
          detail: inside,
          icon: <FileIcon />,
          run: open,
          acts: () => [
            { title: "Open", key: OPEN, icon: <ArrowRightIcon />, run: open },
            {
              title: "Quick Look",
              icon: <EyeIcon />,
              run: (window) => peekFile(window, full, project),
            },
            { title: "Show in Files", icon: <FolderIcon />, run: show },
            {
              title: "Add to chat",
              icon: <PaperclipIcon />,
              run: (window) => window.attach({ path: full, project }),
            },
            {
              title: "Copy path",
              icon: <CopyIcon />,
              run: () => copyText(full),
            },
          ],
        }
      }),
    [shown, under, copy, project, line, alone]
  )
  // Alone, no other row stands beside: none yet is not none.
  const asking =
    alone &&
    look &&
    (answer?.words !== words ||
      answer.project !== project ||
      answer.copy !== copy)
  useLayoutEffect(() => found(rows, asking), [found, rows, asking])
  return null
}

/** What `files.find` answered, and for what. */
type Answer = {
  project: string
  /** The Copy they were found in, where they were. */
  copy?: string
  words: string
  /** The folder they were found under, as the engine read it. */
  dir?: string
  paths: string[]
}
