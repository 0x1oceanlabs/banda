/** Where what waits for a machine is kept (`Waiting`, queue.ts): this
 * device's storage, or memory where it has none. */

/**
 * Where what waits is kept: texts by key, as a device's storage keeps
 * them, shared by every window on the device. Each message is kept under
 * a key of its own, and what each window does under its own, so no
 * window's write takes back another's.
 */
export type WaitingStorage = {
  /** Each text kept now, by its key. */
  read: () => ReadonlyMap<string, string>
  /** Keeps `text` under `key`; null forgets it. */
  write: (key: string, text: string | null) => void
  /** Hears another window change what is kept; returns how to stop. */
  follow: (heard: () => void) => () => void
}

/** What waits, kept in memory: gone as the window goes, and this
 * window's alone. */
export function inMemory(): WaitingStorage {
  const kept = new Map<string, string>()
  return {
    read: () => new Map(kept),
    write: (key, text) => {
      if (text === null) kept.delete(key)
      else kept.set(key, text)
    },
    follow: () => () => undefined,
  }
}

/** A device's storage, as the window's `localStorage` is. */
export type DeviceStorage = {
  readonly length: number
  key: (index: number) => string | null
  getItem: (key: string) => string | null
  setItem: (key: string, value: string) => void
  removeItem: (key: string) => void
}

/** What tells a window that another changed the storage: the window, by
 * its `storage` events. */
export type StorageEvents = {
  addEventListener: (
    type: "storage",
    listener: (event: { key: string | null }) => void
  ) => void
  removeEventListener: (
    type: "storage",
    listener: (event: { key: string | null }) => void
  ) => void
}

/** Where the device's storage keeps what waits. */
const PREFIX = "banda.waiting."

/**
 * What waits, kept in the device's storage under `banda.waiting.`, as the
 * drafts are: `storage` is the window's `localStorage`, read as it is
 * asked for, and `events` the window, whose `storage` events say what
 * another window on the device changed. What the storage does not take,
 * as one full or shut, this window keeps in memory while it lasts.
 */
export function onDevice(
  storage: () => DeviceStorage,
  events?: StorageEvents
): WaitingStorage {
  // What the storage did not take: a text, or null for one it did not
  // forget.
  const here = new Map<string, string | null>()
  return {
    read: () => {
      const all = new Map<string, string>()
      try {
        const kept = storage()
        for (let i = 0; i < kept.length; i++) {
          const key = kept.key(i)
          if (!key?.startsWith(PREFIX)) continue
          const text = kept.getItem(key)
          if (text !== null) all.set(key.slice(PREFIX.length), text)
        }
      } catch {
        // `here` holds what this window kept.
      }
      for (const [key, text] of here)
        if (text === null) all.delete(key)
        else all.set(key, text)
      return all
    },
    write: (key, text) => {
      try {
        const kept = storage()
        if (text === null) kept.removeItem(PREFIX + key)
        else kept.setItem(PREFIX + key, text)
        here.delete(key)
      } catch {
        here.set(key, text)
      }
    },
    follow: (heard) => {
      if (!events) return () => undefined
      const changed = ({ key }: { key: string | null }) => {
        // None, as the storage was cleared.
        if (key === null || key.startsWith(PREFIX)) heard()
      }
      events.addEventListener("storage", changed)
      return () => events.removeEventListener("storage", changed)
    },
  }
}
