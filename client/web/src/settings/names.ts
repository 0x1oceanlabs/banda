/**
 * What the settings' sections and a few places of their pages are called,
 * and how a link names them: read by the pages and by the Banda menu,
 * which takes no page for it (`source.tsx`). An App names its own section.
 */
import {
  BellIcon,
  BugIcon,
  Columns3Icon,
  FileCogIcon,
  FoldersIcon,
  KeyboardIcon,
  type LucideIcon,
  MonitorSmartphoneIcon,
  PaletteIcon,
  PanelLeftIcon,
  SettingsIcon,
  Share2Icon,
  ShieldIcon,
  TabletSmartphoneIcon,
} from "lucide-react"

/** Each of the Window's own sections, by its id. */
export const NAMES = {
  appearance: { title: "Appearance", icon: PaletteIcon },
  sidebar: { title: "Sidebar", icon: PanelLeftIcon },
  tiling: { title: "Tiling", icon: Columns3Icon },
  sounds: { title: "Notifications", icon: BellIcon },
  keys: { title: "Keys", icon: KeyboardIcon },
  projects: { title: "Projects", icon: FoldersIcon },
  machines: { title: "Machines", icon: MonitorSmartphoneIcon },
  devices: { title: "Devices", icon: TabletSmartphoneIcon },
  general: { title: "General", icon: SettingsIcon },
  sharing: { title: "Sharing", icon: Share2Icon },
  problems: { title: "Problems", icon: BugIcon },
  "settings-files": { title: "Settings files", icon: FileCogIcon },
} satisfies Record<string, { title: string; icon: LucideIcon }>

/** A section as `sections.ts` writes it: its id and its name. */
export const named = <Id extends keyof typeof NAMES>(id: Id) => ({
  id,
  ...NAMES[id],
})

/** The lines of the list of sections that hold several, or are called
 * otherwise than the one they hold. */
export const LINES = {
  layout: { title: "Layout", icon: Columns3Icon, ids: ["sidebar"] },
  about: {
    title: "About & privacy",
    icon: ShieldIcon,
    ids: ["general", "sharing", "problems", "settings-files"],
  },
} satisfies Record<
  string,
  { title: string; icon: LucideIcon; ids: (keyof typeof NAMES)[] }
>

/** A Project's trust, by its row's name, and the key a link lights it by. */
export const TRUST = {
  title: "Trust",
  key: (project: string) => `${project}.trust`,
}

/** The places of a page found by their own name: the row a link lights,
 * and its section. A key with a dot is no machine's name. */
export const PLACES = {
  invite: { title: "Invite a member", of: "machines", key: "members.invite" },
  add: { title: "Add a machine", of: "machines", key: "machine.add" },
} satisfies Record<
  string,
  { title: string; of: keyof typeof NAMES; key: string }
>

/** The link that opens the settings with the keys in their search. */
export const SEARCH = "search"
