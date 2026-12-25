/** An engine that dies under its window, and a sound that plays on. */
import { truncateSync, writeFileSync } from "node:fs"
import { expect, type Locator } from "@playwright/test"
import type { Window } from "./window"

/** Kills this machine's engine, which main starts again. */
export async function restartsEngine(window: Window) {
  const engine = window.engine()!
  process.kill(engine, "SIGKILL")
  await expect.poll(() => window.engine() ?? engine).not.toBe(engine)
}

/** Writes six minutes of silence at `path`, a WAV of 64 MB: more than a
 * player reads ahead, so a seek to its end asks the file host again. */
export function putLongSound(path: string) {
  const rate = 44_100
  const data = 64_000_000
  const head = Buffer.alloc(44)
  head.write("RIFF", 0)
  head.writeUInt32LE(36 + data, 4)
  head.write("WAVEfmt ", 8)
  head.writeUInt32LE(16, 16)
  head.writeUInt16LE(1, 20)
  head.writeUInt16LE(2, 22)
  head.writeUInt32LE(rate, 24)
  head.writeUInt32LE(rate * 4, 28)
  head.writeUInt16LE(4, 32)
  head.writeUInt16LE(16, 34)
  head.write("data", 36)
  head.writeUInt32LE(data, 40)
  writeFileSync(path, head)
  truncateSync(path, head.length + data)
}

/** Holds that `audio`, a long sound's player (`putLongSound`), plays on as
 * its engine restarts, and goes on where it is then sought to. */
export async function playsOnPastRestart(window: Window, audio: Locator) {
  const stands = () =>
    audio.evaluate((media: HTMLAudioElement) => ({
      src: media.src,
      at: media.currentTime,
      plays: !media.paused,
      muted: media.muted,
    }))
  await audio.evaluate((media: HTMLAudioElement) => {
    media.muted = true
    return media.play()
  })
  await expect.poll(async () => (await stands()).at).toBeGreaterThan(0)
  const first = await stands()
  await restartsEngine(window)
  // It plays on from what it has read, by the address it had.
  await expect(audio).toHaveAttribute("src", first.src)
  await audio.evaluate((media: HTMLAudioElement) => {
    media.currentTime = 300
  })
  await expect
    .poll(async () => {
      const { src, at, plays, muted } = await stands()
      return src !== first.src && at > 300 && plays && muted
    })
    .toBe(true)
}
