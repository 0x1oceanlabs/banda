/**
 * Another machine as the window draws it (ADR 0095, decision 1): any of
 * Lucide's icons, in the text's colour, muted, with no ground and no
 * colour of its own, as colour is the account's; and its name, as its
 * engine said it and the page cleaned it (`cleanNamed`), drawn as text.
 * The compact form, on a row: the icon at 12 px and the name in
 * `text-meta`. The full form, on a label or a Pane's header: the icon at
 * 14 px and the name.
 */
import type { MachineIcon as Icon, Named } from "@banda/contract/machines"
import {
  DatabaseIcon,
  HardDriveIcon,
  LaptopIcon,
  type LucideIcon,
  MonitorCloudIcon,
  MonitorIcon,
  PcCaseIcon,
  RouterIcon,
  ServerIcon,
  SmartphoneIcon,
  TabletIcon,
} from "lucide-react"
import { cn } from "@banda/ui/lib/utils"
import { isLucide, LucideNamed } from "./lucide-named"

/** The words of Banda's own for five of Lucide's icons, from when a
 * machine had ten: they are still what is written, so a Banda of then
 * draws them. */
const OWN_WORDS: Readonly<Record<string, string>> = {
  desktop: "monitor",
  tower: "pc-case",
  storage: "hard-drive",
  vm: "monitor-cloud",
  phone: "smartphone",
}

/** The one icon of Lucide's a machine cannot take: its name is the word
 * Banda has for another. */
export const NOT_A_MACHINE = "phone"

/** Lucide's name of a machine's `icon`. */
export const lucideOf = (icon: Icon): string =>
  Object.hasOwn(OWN_WORDS, icon) ? OWN_WORDS[icon]! : icon

/** What a machine keeps for Lucide's icon `name`: one word for one icon,
 * so two machines that draw alike say alike. */
export const machineIconOf = (name: string): Icon =>
  Object.keys(OWN_WORDS).find((word) => OWN_WORDS[word] === name) ?? name

/** The ten a machine mostly has, drawn with the page itself. */
const DEVICES: Readonly<Record<string, LucideIcon>> = {
  laptop: LaptopIcon,
  monitor: MonitorIcon,
  "pc-case": PcCaseIcon,
  server: ServerIcon,
  database: DatabaseIcon,
  "hard-drive": HardDriveIcon,
  router: RouterIcon,
  "monitor-cloud": MonitorCloudIcon,
  smartphone: SmartphoneIcon,
  tablet: TabletIcon,
}

/** Whether `icon`, as a machine says it, is one this window draws: a
 * newer Banda's may be none. */
export const isMachineIcon = (icon: unknown): icon is Icon =>
  typeof icon === "string" && isLucide(lucideOf(icon))

/** A machine's icon, at `size` px, drawn only: its name says it. */
export function MachineIcon({
  icon,
  size = 12,
  className,
}: {
  icon: Icon
  size?: 12 | 14 | 16 | 20
  className?: string
}) {
  const name = lucideOf(icon)
  const Device = Object.hasOwn(DEVICES, name) ? DEVICES[name] : undefined
  const drawn = {
    "aria-hidden": true,
    "data-machine-icon": icon,
    size,
    // Its own size in a button or a menu's row too, which size an svg.
    style: { width: size, height: size },
    className: cn("shrink-0", className),
  }
  if (Device) return <Device {...drawn} />
  if (!isLucide(name)) return <MonitorIcon {...drawn} />
  return <LucideNamed {...drawn} name={name} fallback={MonitorIcon} />
}

/**
 * A machine's icon and name: `compact` on a row, its name at most 64 px
 * and cut; `full` on a label or a header; `icon` alone, where a row of
 * one line has no room, its name in the tooltip.
 */
export function MachineMark({
  named,
  form,
  size = form === "full" ? 14 : 12,
  title,
  className,
}: {
  named: Named
  form: "compact" | "full" | "icon"
  /** The icon's, where it is not its form's. */
  size?: 12 | 14 | 16
  /** The tooltip; the name, where the icon draws alone. */
  title?: string
  className?: string
}) {
  return (
    <span
      title={(title ?? (form === "icon" ? named.name : "")) || undefined}
      className={cn(
        "inline-flex min-w-0 shrink-0 items-center text-muted-foreground",
        form === "full" ? "gap-1.5" : "gap-1 text-meta",
        className
      )}
    >
      <MachineIcon icon={named.icon} size={size} />
      {form === "icon" ? (
        <span className="sr-only">{named.name}</span>
      ) : (
        <span className={cn("truncate", form === "compact" && "max-w-16")}>
          {named.name}
        </span>
      )}
    </span>
  )
}
