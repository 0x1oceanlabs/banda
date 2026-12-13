/**
 * Whose copy a settings file is, drawn (#1736, point 4): the mark a group
 * or a row wears, and the quiet line under a file's rows. The words are
 * `whose.ts`'s.
 */
import type { Class } from "@banda/contract/settings"
import type { Named } from "@banda/contract/machines"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { LaptopIcon } from "lucide-react"
import { partsOf, tilde, whoseAbout, whoseWords } from "./whose"

/** The machine Settings shows, as far as the Window knows it. */
export type Whose = { name?: string; icon?: Named["icon"] }

/** Whose copy it is: the device's or the machine's icon, and the words. */
export function WhoseMark({ of, named }: { of: Class; named: Whose }) {
  return (
    <span
      title={whoseAbout(of, named.name)}
      className="inline-flex items-center gap-1 whitespace-nowrap"
    >
      {of === "device" && <LaptopIcon aria-hidden className="size-3" />}
      {of === "machine" && named.icon && <MachineIcon icon={named.icon} />}
      {whoseWords(of, named.name)}
    </span>
  )
}

/** The one quiet line under a file's rows: where the file is, home as
 * `~` and a long path cut in its folders, then whose copy it is. Its
 * name alone while where it is on another machine is not read yet. */
export function FileLine({
  file,
  path,
  of,
  named,
}: {
  file: string
  path?: string
  of: Class
  named: Whose
}) {
  return (
    <p
      data-whose={file}
      className="-mt-2 flex min-w-0 flex-wrap items-center gap-x-1.5 px-1 text-small text-muted-foreground"
    >
      <CutPath path={path ? tilde(path) : file} title={path} />
      <span aria-hidden>·</span>
      <WhoseMark of={of} named={named} />
    </p>
  )
}

/** `path` in mono, cut in its folders where it is long, its name kept. */
export function CutPath({ path, title }: { path: string; title?: string }) {
  const { folders, name } = partsOf(path)
  return (
    <span title={title} className="flex min-w-0 font-mono">
      <span className="truncate">{folders}</span>
      <span className="shrink-0">{name}</span>
    </span>
  )
}
