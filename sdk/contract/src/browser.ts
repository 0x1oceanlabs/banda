/**
 * The browser module's words for TypeScript: a tab as its tools for
 * Agents see it, name it, read it, open it, move it and act in it (ADR
 * 0029), a tab the Person lent a Thread (ADR 0083), its `browser.toml`
 * as the look resolves it (ADR 0013, ADR 0016), the setup of a
 * machine's browser for Agents, and a machine's tab as a Pane watches it
 * (ADR 0132).
 */
import type { Browser } from "./generated/browser/Browser"
import type { ModuleFile } from "./look"

export type { Browser } from "./generated/browser/Browser"
export type { Act } from "./generated/browser/Act"
export type { Action } from "./generated/browser/Action"
export type { Chooser } from "./generated/browser/Chooser"
export type { GivenFile } from "./generated/browser/GivenFile"
export type { PutFile } from "./generated/browser/PutFile"
export type { Dialog } from "./generated/browser/Dialog"
export type { Handoff } from "./generated/browser/Handoff"
export type { Lending } from "./generated/browser/Lending"
export type { WindowStep } from "./generated/browser/WindowStep"
export type { LentAsk } from "./generated/browser/LentAsk"
export type { Direction } from "./generated/browser/Direction"
export type { Navigate } from "./generated/browser/Navigate"
export type { OneTab } from "./generated/browser/OneTab"
export type { Open } from "./generated/browser/Open"
export type { ReadTab } from "./generated/browser/ReadTab"
export type { SeenTab } from "./generated/browser/SeenTab"
export type { Screenshot } from "./generated/browser/Screenshot"
export type { Shown } from "./generated/browser/Shown"
export type { SiteRule } from "./generated/browser/SiteRule"
export type { WaitFor } from "./generated/browser/WaitFor"
export type { Tabs } from "./generated/browser/Tabs"
export type { Setup } from "./generated/browser/Setup"
export type { SetupStep } from "./generated/browser/SetupStep"
export type { TabPlace } from "./generated/browser/TabPlace"
export type { Watch } from "./generated/browser/Watch"
export type { Watched } from "./generated/browser/Watched"
export type { PointerShape } from "./generated/browser/PointerShape"
export type { WatchEnd } from "./generated/browser/WatchEnd"
export type { Seen } from "./generated/browser/Seen"
export type { Driving } from "./generated/browser/Driving"
export type { Point } from "./generated/browser/Point"
export type { Acts } from "./generated/browser/Acts"
export type { Input } from "./generated/browser/Input"
export type { TouchPoint } from "./generated/browser/TouchPoint"
export type { Handed } from "./generated/browser/Handed"
export type { Question } from "./generated/browser/Question"

/** Banda's browser, as `banda look` gives it with no `browser.toml`: for
 * before the first look and outside the desktop. */
export const DEFAULT_BROWSER: Browser = {
  tabs: "row",
  search: "https://duckduckgo.com/?q=%s",
  pinned: [],
  blocker: true,
  spelling: true,
  sites: {},
  tools: true,
  screenshots: false,
  idle_minutes: 30,
}

/** The key of `site` in `browser.toml`: `agents.sites."github.com"`. */
export const siteKey = (site: string) => `agents.sites.${JSON.stringify(site)}`

/** The names of keys that type what they do not say. */
const TYPES = new Set(["Dead", "Process", "Unidentified"])

/** The letter a key pressed in a machine's tab has in a chord, as Ctrl+C,
 * for the device that sends it and the driver that presses it: the Latin
 * one it types, or its place's on a layout with none, as a Cyrillic one
 * (#5734). A sign has none, as Dvorak's at Z's place, but with Shift, as
 * an Arabic layout has signs there; nor has a named key, as Tab. */
export function letterOf({
  key,
  code,
  shiftKey,
}: {
  key: string
  code: string
  shiftKey: boolean
}): string | undefined {
  if (/^[a-z]$/i.test(key)) return key.toLowerCase()
  const shifted = shiftKey && key.length === 1
  if (/^[ -~]+$/.test(key) && !shifted && !TYPES.has(key)) return undefined
  return /^Key([A-Z])$/.exec(code)?.[1]?.toLowerCase()
}

/** The browser's `browser.toml`. */
export const BROWSER_FILE: ModuleFile<Browser> = {
  name: "browser.toml",
  before: DEFAULT_BROWSER,
}
