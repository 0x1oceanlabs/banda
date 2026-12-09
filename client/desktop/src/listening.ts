/**
 * Which process listens on a loopback port, as the system says it:
 * /proc on Linux, `netstat -ano`'s lines on Windows. `routes.ts` asks it
 * of the port a forward or a door it started took.
 */
import { readdirSync, readFileSync, readlinkSync } from "node:fs"

/** Whether one of process `pid`'s files is the socket /proc/net/tcp says
 * listens on loopback port `port`. */
export function heldOnLinux(pid: number, port: number): boolean {
  const at = `:${port.toString(16).toUpperCase().padStart(4, "0")}`
  try {
    const sockets = new Set(
      readFileSync("/proc/net/tcp", "utf8")
        .split("\n")
        .slice(1)
        .map((line) => line.trim().split(/\s+/))
        .filter(
          ([, local, , state]) =>
            state === "0A" &&
            (local === `0100007F${at}` || local === `7F000001${at}`)
        )
        .map((fields) => `socket:[${fields[9]}]`)
    )
    if (sockets.size === 0) return false
    return readdirSync(`/proc/${pid}/fd`).some((fd) => {
      try {
        return sockets.has(readlinkSync(`/proc/${pid}/fd/${fd}`))
      } catch {
        return false
      }
    })
  } catch {
    return false
  }
}

/** The processes `netstat -ano` says listen on loopback port `port`:
 * a TCP line from `127.0.0.1:<port>` to `0.0.0.0:0`, whatever word the
 * system's language has for its state, its pid last. */
export const listenersIn = (said: string, port: number) =>
  said.split(/\r?\n/).flatMap((line) => {
    const fields = line.trim().split(/\s+/)
    return fields[0] === "TCP" &&
      fields[1] === `127.0.0.1:${port}` &&
      fields[2] === "0.0.0.0:0"
      ? [Number(fields.at(-1))]
      : []
  })
