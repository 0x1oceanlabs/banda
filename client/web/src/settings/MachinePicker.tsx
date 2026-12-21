/**
 * A machine's name and icon, as Settings → Machines edits them (ADR 0095,
 * decisions 1 and 9): its name in a field, up to 16 characters; any icon
 * of Lucide's (#4878), those other machines have greyed and still free to
 * take; and how it shows, on a label (the full form) and on a row (the
 * compact form, after the Project). The name is written on Enter or as the
 * field loses the focus, an icon as it is picked; where, the caller says.
 */
import { useState } from "react"
import type { ProjectSummary } from "@banda/contract"
import type { MachineIcon as Icon, Named } from "@banda/contract/machines"
import { IconPicker } from "@banda/ui/components/icon-picker"
import { Input } from "@banda/ui/components/input"
import {
  lucideOf,
  machineIconOf,
  MachineMark,
  NOT_A_MACHINE,
} from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { NAME_MOST, SUGGESTED } from "./machines"

export function MachinePicker({
  named,
  about,
  taken,
  project,
  disabled,
  onName,
  onIcon,
}: {
  /** Its name and icon now. */
  named: Named
  /** Where they are written, under the title. */
  about: string
  /** The names of the other machines that have each icon. */
  taken: ReadonlyMap<Icon, readonly string[]>
  /** A Project of its, for the row's preview. */
  project?: ProjectSummary
  disabled?: boolean
  /** Writes its name; an empty one goes back to what Banda finds. */
  onName: (name: string) => void
  onIcon: (icon: Icon) => void
}) {
  // What the field holds, for the preview, until its name is written.
  const [draft, setDraft] = useState<{ was: string; text: string }>()
  const text = draft && draft.was === named.name ? draft.text : named.name
  const shown = { name: text.trim() || named.name, icon: named.icon }
  const commit = () => {
    if (text.trim() !== named.name) onName(text.trim())
  }
  return (
    <div className="flex flex-col gap-2.5">
      <div>
        <div className="text-ui font-medium">Name and icon</div>
        <div className="text-meta text-muted-foreground">{about}</div>
      </div>
      <Input
        aria-label="Machine name"
        value={text}
        maxLength={NAME_MOST}
        disabled={disabled}
        autoFocus
        onChange={(event) =>
          setDraft({ was: named.name, text: event.target.value })
        }
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit()
        }}
      />
      <IconPicker
        // The name, and how it shows, stand around it in the popover.
        className="[--icons-around:23rem]"
        value={lucideOf(named.icon)}
        suggested={SUGGESTED}
        taken={new Map([...taken].map(([icon, has]) => [lucideOf(icon), has]))}
        without={NOT_A_MACHINE}
        disabled={disabled}
        onPick={(name) => {
          const icon = machineIconOf(name)
          if (icon !== named.icon) onIcon(icon)
        }}
      />
      <div
        aria-label="How it shows"
        className="flex flex-col gap-1.5 rounded-control border px-2.5 py-2 text-meta"
      >
        <div className="flex items-center gap-2">
          <span className="w-10 shrink-0 text-muted-foreground">Label</span>
          <MachineMark named={shown} form="full" />
        </div>
        <div className="flex min-w-0 items-center gap-2">
          <span className="w-10 shrink-0 text-muted-foreground">Row</span>
          <span className="flex min-w-0 items-center gap-1.5">
            {project && <ProjectSign project={project} size={14} />}
            <span className="truncate">{project?.name ?? "Project"}</span>
            <MachineMark named={shown} form="compact" />
          </span>
        </div>
      </div>
    </div>
  )
}
