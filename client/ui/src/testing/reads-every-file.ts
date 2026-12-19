/**
 * How long a check that parses every drawing file (architecture.ts) may
 * take, in milliseconds, set by each in its file. Each test file runs in a
 * process of its own, so each such check reads and parses them all again:
 * about a second alone, and past vitest's 5 s on a busy machine beside the
 * others (#4426).
 */
export const READS_EVERY_FILE = 30_000
