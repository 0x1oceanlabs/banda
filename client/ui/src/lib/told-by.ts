/** An error boundary that may tell the Person what it caught itself, and
 * what to do, where nothing of Banda is at fault: `told` says then, for the
 * log, what it was. */
export type Telling = { told(): string | undefined }

/** What `boundary` says of what it caught, which is then no Problem. */
export const toldBy = (boundary: unknown): string | undefined =>
  (boundary as Partial<Telling> | null | undefined)?.told?.()
