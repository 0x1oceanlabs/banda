/**
 * The Projects whose trust the Person put off on this device (ADR 0098,
 * decision 16, as amended 2026-12-17): a Project not trusted is said
 * over the composer of its own Tasks until they trust it, or say not
 * now: on that line, as they add it ("Not yet") or as they stop trusting
 * it; the mode's menu says it still. The engine keeps no answer but trust
 * itself, so this device keeps the rest, for the window and the Apps
 * alike; a window whose storage keeps nothing asks again as it starts.
 */
import { useMemo } from "react"
import type { ProjectId } from "@banda/contract"
import { kept } from "./kept"

/** The attribute what asks of a Project's trust carries, its id: its
 * card in the sidebar, the line over its Tasks' composer, the mode's
 * menu. The window's trust card stands by it (`askTrust`). */
export const PROJECT_CARD = "data-project-card"

/** When the Person put each off, by its id. */
const putOff = kept(
  "banda.trust.not-now",
  (value: unknown): value is number => typeof value === "number"
)

/** The Person put off trusting `project`: its line goes, on this device. */
export function notNow(project: ProjectId, now = Date.now()): void {
  if (!(project in putOff.read())) putOff.put(project, now)
}

/** The Projects whose trust the Person put off, as they change. */
export function useNotNow(): ReadonlySet<ProjectId> {
  const record = putOff.use()
  return useMemo(() => new Set(Object.keys(record) as ProjectId[]), [record])
}
