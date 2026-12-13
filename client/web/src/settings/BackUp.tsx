/**
 * A Project's Backup group (ADR 0184, step 5a, #3231): one file of the
 * Project, its Tasks, its data and its folder, written where the Person
 * names it on the machine the Project is on, and what stayed out of it,
 * by why. The engine makes the file and says what it left out; this asks
 * and shows. A first backup, while the network has no recovery phrase,
 * shows the phrase once before the file is made.
 */
import { useCallback, useRef, useState } from "react"
import type { Answer, Engine, ProjectSummary } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import { Input } from "@banda/ui/components/input"
import { Group, RowFrame } from "@banda/ui/components/setting-row"
import { Spinner } from "@banda/ui/components/spinner"
import { useAct } from "@banda/ui/hooks/use-act"
import { useRead } from "@banda/ui/hooks/use-read"
import { bytes, duration } from "@banda/ui/lib/words"
import { ArchiveIcon, CircleCheckIcon } from "lucide-react"
import { PhraseDialog } from "../devices/PhraseDialog"
import { partsOf } from "./whose"

/** A path that stayed out of a Project's file, and why. */
type LeftOut = Answer<"projects.backup">["left_out"][number]
type Left = LeftOut["why"]

/** What a backup made, as the group shows it below its field. */
type Made = {
  to: string
  size: number
  took: number
  /** What stayed out, by why. */
  left: { why: Left; paths: string[] }[]
}

/** The recovery phrase's words, made here and not kept yet: the dialog
 * shows them again at each Back up until its box is ticked. The page holds
 * them while it is open, past these settings and the Project they were
 * made in; Banda keeps them nowhere else. */
let unkept: readonly string[] | undefined

/** The Backup group of `project`'s settings, on `engine`, its machine's. */
export function BackUpGroup({
  engine,
  project,
}: {
  engine: Engine
  project: ProjectSummary
}) {
  const [to, setTo] = useState(() => fileFor(project.name, Date.now()))
  const [made, setMade] = useState<Made>()
  const [words, setShown] = useState(() => unkept)
  const setWords = (made: readonly string[] | undefined) => {
    unkept = made
    setShown(made)
  }
  const [showing, setShowing] = useState(false)
  const { busy, problem, act } = useAct()
  // Where the keys go back as the dialog closes: its button is off while
  // the phrase is made, and keys that fell out of the Sheet take it away.
  const field = useRef<HTMLInputElement>(null)
  // Whether the network has a recovery phrase yet: only its owner reads
  // it, and for anyone else the engine says what a backup needs.
  const read = useCallback(
    () => engine.call("network.list", {}).then((listed) => listed.recovery),
    [engine]
  )
  const recovery = useRead(read)
  // A phrase kept here, or found made since the read.
  const [known, setKnown] = useState(false)
  const first =
    words !== undefined ||
    (!known && recovery.state === "ready" && recovery.value === undefined)
  // A second press while the first is asked waits for none of it: a
  // second phrase would replace the first.
  const starting = useRef(false)

  const backUp = async () => {
    setMade(undefined)
    const started = Date.now()
    const file = to.trim()
    const ask = { project: project.id, to: file }
    const backed = await act(() => engine.call("projects.backup", ask))
    if (!backed) return
    const took = Date.now() - started
    const left = leftByWhy(backed.left_out)
    setMade({ to: file, size: backed.size, took, left })
  }
  const start = async () => {
    if (starting.current) return
    starting.current = true
    await ask().finally(() => (starting.current = false))
  }
  const ask = async () => {
    if (words) return setShowing(true)
    if (!first) return backUp()
    // Asked again: a phrase made elsewhere since is the one, never
    // replaced by a second.
    const listed = await act(() => engine.call("network.list", {}))
    if (!listed) return
    if (listed.recovery !== undefined) {
      setKnown(true)
      return backUp()
    }
    const phrase = await act(() => engine.call("network.phrase", {}))
    if (!phrase) return
    setWords(phrase.words)
    setShowing(true)
  }

  return (
    <Group title="Backup">
      <RowFrame
        dataKey="backup"
        title="Back up"
        about={`One file of ${project.name}: its Tasks, its data and its folder, work not committed too. ${
          first
            ? "Your first backup shows your recovery phrase once, before it is made."
            : "It opens on your devices and by your recovery phrase."
        }`}
        wide
      >
        <div className="flex flex-col gap-2">
          <form
            className="flex items-center gap-2"
            onSubmit={(event) => {
              event.preventDefault()
              void start()
            }}
          >
            <Input
              ref={field}
              aria-label="Backup file"
              aria-invalid={problem !== undefined}
              className="font-mono"
              value={to}
              disabled={busy}
              spellCheck={false}
              onChange={(event) => setTo(event.currentTarget.value)}
            />
            <Button
              type="submit"
              size="sm"
              variant="outline"
              disabled={
                busy || recovery.state === "loading" || to.trim() === ""
              }
            >
              {busy ? <Spinner /> : <ArchiveIcon />}
              {busy ? "Backing up…" : first ? "Back up…" : "Back up"}
            </Button>
          </form>
          {problem && (
            <p role="alert" className="text-meta text-destructive">
              {problem}
            </p>
          )}
          {made && <Answer made={made} />}
        </div>
      </RowFrame>
      <PhraseDialog
        words={showing ? words : undefined}
        then="Back up"
        back={field}
        onClose={() => setShowing(false)}
        onKept={() => {
          setShowing(false)
          setWords(undefined)
          setKnown(true)
          void backUp()
        }}
      />
    </Group>
  )
}

/** What a backup made: where, how big, how long, and what stayed out. */
function Answer({ made }: { made: Made }) {
  const { folders, name } = partsOf(made.to)
  return (
    <div className="flex flex-col gap-2 rounded-card bg-muted/50 p-3 text-meta">
      <div className="flex items-center gap-2">
        <CircleCheckIcon className="size-3.5 shrink-0 text-muted-foreground" />
        <span className="flex min-w-0 font-mono" title={made.to}>
          <span className="truncate">{folders}</span>
          <span className="shrink-0">{name}</span>
        </span>
        <span className="shrink-0 text-muted-foreground">
          {bytes(made.size)}
          {made.took >= 1000 && ` · ${duration(made.took)}`}
        </span>
        <CopyButton text={made.to} label="Copy path" className="ml-auto" />
      </div>
      {made.left.length === 0 ? (
        <p className="text-muted-foreground">Nothing left out.</p>
      ) : (
        <div className="flex flex-col gap-1">
          <span className="font-medium">Left out</span>
          {made.left.map(({ why, paths }) => (
            <div key={why} className="flex gap-3 text-muted-foreground">
              <span className="w-44 shrink-0">{LEFT[why].title}</span>
              <span className="flex min-w-0 flex-wrap gap-x-2">
                {paths.map((path) => (
                  <code key={path} className="font-mono text-foreground">
                    {path}
                  </code>
                ))}
                {LEFT[why].note && <span>{LEFT[why].note}</span>}
              </span>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}

/** Each reason a path stayed out, in the words the group shows, and what
 * the file holds of it where it holds something. */
const LEFT: Record<Left, { title: string; note?: string }> = {
  folder: {
    title: "Its folder",
    note: "no repository with a commit: Banda does not carry such a folder yet",
  },
  ignored_folder: { title: "A build makes them again" },
  too_big: { title: "Too big to carry" },
  submodule: {
    title: "From its own remote",
    note: "a repository inside: the file holds its commit",
  },
  lfs: { title: "Kept by git LFS", note: "the file holds their pointers" },
  copy: { title: "Copies", note: "its branch is in the file, not its folder" },
  unreadable: { title: "Banda could not read" },
}

/** What stayed out, grouped by why, in `LEFT`'s order. */
function leftByWhy(left: readonly LeftOut[]): { why: Left; paths: string[] }[] {
  return (Object.keys(LEFT) as Left[])
    .map((why) => ({
      why,
      paths: left.filter((one) => one.why === why).map((one) => one.path),
    }))
    .filter(({ paths }) => paths.length > 0)
}

/** The file a backup of `name` made on the day `at` goes to, by default:
 * `~/Backups/atlas-2026-12-13.banda`. */
export function fileFor(name: string, at: number): string {
  const day = new Date(at)
  const pad = (n: number) => String(n).padStart(2, "0")
  const date = `${day.getFullYear()}-${pad(day.getMonth() + 1)}-${pad(day.getDate())}`
  const safe = name.trim().replace(/[\s/\\:*?"<>|]+/g, "-") || "project"
  return `~/Backups/${safe}-${date}.banda`
}
