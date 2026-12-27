// @vitest-environment happy-dom
import type { Engine } from "@banda/contract"
import { act, useState } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { fileKey } from "../devices/seal"
import { isRestoreStep, restoreRows } from "./add"
import type { Branch } from "./menu"
import { useRestore } from "./restore"

vi.mock("../devices/seal", () => ({ fileKey: vi.fn() }))
const error = vi.hoisted(() => vi.fn())
vi.mock("@banda/ui/components/sonner", () => ({ toast: { error } }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const from = "/backups/atlas.banda"
const folder = "/work/atlas"
const peeked = { name: "atlas", made_at: 1, here: false, folder }
const project = { id: "p", name: "atlas" }
const file: Branch = { kind: "source", source: "file", id: "project.add.file" }

afterEach(() => {
  vi.resetAllMocks()
})

/** Let the engine answer after the Person moves on. */
function delayed<T>(answer: T) {
  let finish!: (refused?: boolean) => void
  const promise = new Promise<T>((resolve, reject) => {
    finish = (refused) => (refused ? reject(new Error()) : resolve(answer))
  })
  return { promise, finish }
}

/** Start on the menu's file step. Take the same rows the menu offers. */
async function menu() {
  const call = vi.fn().mockResolvedValueOnce({ keys: [] })
  const command = vi.fn()
  const engine = { call, command } as unknown as Engine
  const landed = vi.fn()
  const restart = vi.fn()
  let restore!: ReturnType<typeof useRestore>
  let step: Branch | undefined
  let back!: () => void
  function Menu() {
    const [path, setPath] = useState<Branch[]>([file])
    back = () => setPath(path.slice(0, -1))
    step = path.at(-1)
    restore = useRestore(
      engine,
      path,
      (next, words) => {
        restart(next, words)
        setPath(next)
      },
      landed
    )
    return null
  }
  const root = createRoot(document.createElement("div"))
  await act(() => root.render(<Menu />))
  const pick = (id: string) => {
    if (!isRestoreStep(step)) throw new Error("No restore step")
    const row = restoreRows(step, folder, undefined).find(
      (row) => row.id === id
    )
    if (row?.kind !== "restore" || !row.how) throw new Error(id)
    return restore.advance(row.how)
  }
  return {
    call,
    command,
    landed,
    restart,
    pick,
    choose: (id: string) => act(() => pick(id)),
    step: () => step?.kind,
    state: () => restore,
    open: (phrase?: string) => act(() => restore.open(from, phrase)),
    back: () => act(back),
    close: () => act(() => root.unmount()),
  }
}

test("a device opens the file, the copy is chosen and only the trust answer restores it", async () => {
  const m = await menu()
  vi.mocked(fileKey).mockResolvedValue("device")
  m.call.mockResolvedValueOnce({ ...peeked, here: true })
  await m.open()
  expect(m.call.mock.calls).toEqual([
    ["projects.sealed_to", { from }],
    ["projects.peek", { from, key: "device" }],
  ])
  expect(m.step()).toBe("here")
  await m.choose("restore.copy")
  expect(m.step()).toBe("landing")
  await m.choose("restore.here")
  expect(m.step()).toBe("vouch")
  expect(m.command).not.toHaveBeenCalled()
  m.command.mockResolvedValueOnce(project)
  await m.choose("restore.not-yet")
  expect(m.command).toHaveBeenCalledExactlyOnceWith("projects.restore", {
    from,
    folder,
    key: "device",
    copy: true,
    trusted: false,
  })
  expect(m.landed).toHaveBeenCalledExactlyOnceWith(project, true)
  await m.close()
})

test("a refused device key leaves the phrase, a refused folder leaves the path to edit", async () => {
  const m = await menu()
  vi.mocked(fileKey).mockResolvedValue("device")
  m.call.mockRejectedValueOnce(new Error())
  await m.open()
  expect(m.step()).toBe("phrase")
  expect(m.state().problem).toBeTruthy()
  m.call.mockResolvedValueOnce(peeked)
  await m.open("test words")
  expect(m.step()).toBe("landing")
  expect(m.state().problem).toBeUndefined()
  await m.choose("restore.here")
  m.command.mockRejectedValueOnce(new Error())
  await m.choose("restore.trust")
  expect(m.command).toHaveBeenCalledExactlyOnceWith("projects.restore", {
    from,
    folder,
    phrase: "test words",
    trusted: true,
  })
  expect(m.step()).toBe("landing")
  expect(m.restart.mock.lastCall?.[1]).toBe(folder)
  expect(m.state().problem).toBeTruthy()
  expect(m.landed).not.toHaveBeenCalled()
  expect(error).not.toHaveBeenCalled()
  await m.close()
})

test("the instructions a file comes with are its Agents' only by the trust answer that showed them", async () => {
  for (const [answer, says] of [
    ["restore.trust", { trusted: true, instructions: "Be brief." }],
    ["restore.not-yet", { trusted: false }],
  ] as const) {
    const m = await menu()
    vi.mocked(fileKey).mockResolvedValue("device")
    m.call.mockResolvedValueOnce({ ...peeked, instructions: "Be brief." })
    await m.open()
    await m.choose("restore.here")
    m.command.mockResolvedValueOnce(project)
    await m.choose(answer)
    expect(m.command).toHaveBeenCalledExactlyOnceWith("projects.restore", {
      from,
      folder,
      key: "device",
      ...says,
    })
    await m.close()
    vi.resetAllMocks()
  }
})

test("leaving before the file's recipients arrive skips the device lookup", async () => {
  const m = await menu()
  const recipients = delayed({ keys: [] })
  m.call.mockReset().mockReturnValueOnce(recipients.promise)
  await act(() => {
    void m.state().open(from)
  })
  await m.back()
  await act(async () => recipients.finish())
  expect(fileKey).not.toHaveBeenCalled()
  expect(m.restart).not.toHaveBeenCalled()
  await m.close()
})

test("closing the menu while the device opens a file sends no preview", async () => {
  const m = await menu()
  const key = delayed("device")
  vi.mocked(fileKey).mockReturnValueOnce(key.promise)
  await act(async () => {
    void m.state().open(from)
  })
  expect(fileKey).toHaveBeenCalledOnce()
  await m.close()
  await act(async () => key.finish())
  expect(m.call).toHaveBeenCalledExactlyOnceWith("projects.sealed_to", { from })
  expect(m.restart).not.toHaveBeenCalled()
})

test.each(["opened", "refused"])(
  "Back discards a late preview (%s)",
  async (result) => {
    const m = await menu()
    vi.mocked(fileKey).mockResolvedValue(undefined)
    await m.open()
    expect(m.step()).toBe("phrase")
    const reply = delayed(peeked)
    m.call.mockReturnValueOnce(reply.promise)
    await act(() => {
      void m.state().open(from, "test words")
    })
    expect(m.state().busy).toBe(true)
    await m.back()
    await act(async () => reply.finish(result === "refused"))
    expect(m.step()).toBe("source")
    expect(m.state().problem).toBeUndefined()
    expect(m.state().busy).toBe(false)
    expect(m.restart).toHaveBeenCalledOnce()
    await m.close()
  }
)

test.each(["restored", "refused"])(
  "a command still reports its result after dismissal (%s)",
  async (result) => {
    const m = await menu()
    vi.mocked(fileKey).mockResolvedValue("device")
    m.call.mockResolvedValueOnce(peeked)
    await m.open()
    await m.choose("restore.here")
    const reply = delayed(project)
    m.command.mockReturnValueOnce(reply.promise)
    await act(() => {
      void m.pick("restore.trust")
    })
    expect(m.state().busy).toBe(true)
    await m.close()
    await act(async () => reply.finish(result === "refused"))
    if (result === "restored") {
      expect(m.landed).toHaveBeenCalledExactlyOnceWith(project, false)
      expect(error).not.toHaveBeenCalled()
    } else {
      expect(m.landed).not.toHaveBeenCalled()
      expect(error).toHaveBeenCalledExactlyOnceWith(
        expect.stringContaining("atlas was not restored")
      )
    }
  }
)
