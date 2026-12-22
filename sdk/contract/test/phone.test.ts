/**
 * The bridge between the page and the phone's app (ADR 0202, decision
 * 6): what reads as a message on each side, and that the file names no
 * word of the protocol, as the link does not (`platform/link/tests`).
 */
import { readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "vitest"
import {
  pageSaid,
  phoneSaid,
  type FromPage,
  type PhoneSays,
} from "../src/phone"
import { DOES } from "../src/generated/does"
import type { ProjectId } from "../src/generated/ProjectId"

const ROUTE = "one/p/agents.task/t/writes"
const TOKEN = "the-token"
const line = (said: object) => JSON.stringify(said)

test("the phone reads a message of the page that carries its token, and gives it back without it", () => {
  const says: FromPage[] = [
    { token: TOKEN, says: "place", id: 1 },
    { token: TOKEN, says: "sign", id: 2, message: "a\nb" },
    {
      token: TOKEN,
      says: "verify",
      id: 3,
      publicKey: "k",
      message: "m",
      sig: "s",
    },
    { token: TOKEN, says: "open", socket: 0, url: "banda://machine" },
    { token: TOKEN, says: "send", socket: 0, text: "{}" },
    { token: TOKEN, says: "close", socket: 0 },
    { token: TOKEN, says: "title", route: `#${ROUTE}`, title: "A Task" },
    {
      token: TOKEN,
      says: "opens",
      route: `#${ROUTE}`,
      project: "p" as ProjectId,
      pane: { kind: "file", args: { path: "a" } },
    },
    { token: TOKEN, says: "writes", route: `#${ROUTE}`, text: "a line" },
    {
      token: TOKEN,
      says: "writes",
      route: `#${ROUTE}`,
      text: "a line",
      quote: true,
    },
    { token: TOKEN, says: "sent", id: 0 },
    { token: TOKEN, says: "unsent", id: 1, why: "The machine is away." },
    { token: TOKEN, says: "asking", route: `#${ROUTE}`, open: true },
    { token: TOKEN, says: "asking", route: `#${ROUTE}`, open: false },
  ]
  for (const { token, ...said } of says) {
    // With a key the message does not name, which is not given on.
    const crossed = line({ ...said, token, more: 1 })
    expect(pageSaid(crossed, TOKEN), said.says).toEqual(said)
  }
})

test("the phone answers nothing to a line with no token, or another's", () => {
  const said = { says: "sign", id: 1, message: "m" }
  expect(pageSaid(line(said), TOKEN)).toBeUndefined()
  expect(pageSaid(line({ ...said, token: "another" }), TOKEN)).toBeUndefined()
  // A phone that wrote no token takes nothing, an empty one least of all.
  expect(pageSaid(line({ ...said, token: "" }), "")).toBeUndefined()
  expect(pageSaid(line({ ...said, token: TOKEN }), TOKEN)).toBeDefined()
})

test("the phone takes no line that does not read whole", () => {
  const not = [
    "",
    "not json",
    "null",
    "[]",
    line({ token: TOKEN }),
    line({ token: TOKEN, says: "format" }),
    line({ token: TOKEN, says: "title", title: "A late title" }),
    line({ token: TOKEN, says: "writes", text: "A late draft" }),
    line({ token: TOKEN, says: "asking", open: true }),
    line({
      token: TOKEN,
      says: "opens",
      project: "p",
      pane: { kind: "k", args: {} },
    }),
    line({ token: TOKEN, says: "sign", id: 1 }),
    line({ token: TOKEN, says: "sign", id: "1", message: "m" }),
    line({ token: TOKEN, says: "sign", id: -1, message: "m" }),
    line({ token: TOKEN, says: "place", id: 1.5 }),
    line({ token: TOKEN, says: "open", socket: 0 }),
    line({ token: TOKEN, says: "send", socket: 0, text: 1 }),
    line({
      token: TOKEN,
      says: "opens",
      route: `#${ROUTE}`,
      project: "p",
      pane: null,
    }),
    line({
      token: TOKEN,
      says: "opens",
      route: `#${ROUTE}`,
      project: "p",
      pane: { kind: "k" },
    }),
    line({
      token: TOKEN,
      says: "opens",
      route: `#${ROUTE}`,
      project: "",
      pane: { kind: "", args: [] },
    }),
    line({
      token: TOKEN,
      says: "opens",
      route: `#${ROUTE}`,
      project: "p/q",
      pane: { kind: "k", args: {} },
    }),
    line({ token: TOKEN, says: "open", socket: 1.5, url: "u" }),
    // What does not cross: `Runs`' `random` and `hmac`.
    line({ token: TOKEN, says: "random", id: 1, length: 32 }),
    line({ token: TOKEN, says: "hmac", id: 1, secret: "s", message: "m" }),
    line({ token: TOKEN, says: "writes", route: `#${ROUTE}` }),
    line({
      token: TOKEN,
      says: "writes",
      route: `#${ROUTE}`,
      text: "t",
      quote: false,
    }),
    line({ token: TOKEN, says: "sent" }),
    line({ token: TOKEN, says: "unsent", id: 1 }),
    line({ token: TOKEN, says: "asking", route: `#${ROUTE}` }),
    line({ token: TOKEN, says: "asking", route: `#${ROUTE}`, open: 1 }),
    line({ token: TOKEN, says: "under", top: 0, bottom: 0 }),
    // What only the phone says.
    line({
      token: TOKEN,
      says: "written",
      id: 1,
      text: "t",
      route: "#one/p/agents.task/t/writes",
    }),
    line({ token: TOKEN, says: "answer", id: 1, ok: true }),
    line({ token: TOKEN, says: "text", socket: 0, text: "{}" }),
  ]
  for (const text of not) expect(pageSaid(text, TOKEN), text).toBeUndefined()
})

test("the page reads the phone's answers and what a socket heard", () => {
  const says: PhoneSays[] = [
    { says: "answer", id: 1, ok: "sig" },
    {
      says: "answer",
      id: 2,
      ok: {
        url: "banda://machine",
        origin: "banda-phone://app",
        device: "d",
        hostKey: "k",
      },
    },
    { says: "answer", id: 4, ok: true },
    { says: "answer", id: 3, refused: "Banda signs only its own greeting." },
    { says: "opened", socket: 0 },
    { says: "text", socket: 0, text: "{}" },
    { says: "closed", socket: 0 },
    {
      says: "written",
      id: 0,
      text: "a line\nand another",
      route: "#one/p/agents.task/t/writes",
    },
    { says: "under", top: 96, bottom: 0 },
  ]
  for (const said of says)
    expect(phoneSaid(line(said)), said.says).toEqual(said)
})

test("the page takes no line of the phone's that does not read whole", () => {
  const not = [
    "not json",
    "7",
    line({ says: "answer", id: 1 }),
    line({ says: "answer", id: 1, refused: 5 }),
    line({ says: "answer", id: 1, ok: 1, refused: "both" }),
    line({ says: "answer", id: 1, ok: null }),
    line({ says: "answer", id: 1, ok: 1 }),
    line({ says: "answer", id: 1, ok: { url: "u", device: "d" } }),
    line({ says: "answer", ok: 1 }),
    line({ says: "text", socket: 0 }),
    line({ says: "opened" }),
    line({ says: "written", id: 1, route: "#one/p/agents.task/t/writes" }),
    line({ says: "written", id: 1, text: "t" }),
    line({ says: "written", text: "t", route: "#one/p/agents.task/t/writes" }),
    line({ says: "under", top: 96 }),
    line({ says: "under", top: -1, bottom: 0 }),
    line({ says: "under", top: 0.5, bottom: 0 }),
    // What only the page says.
    line({ says: "sent", id: 1 }),
    line({ says: "asking", route: `#${ROUTE}`, open: true }),
    line({ says: "sign", id: 1, message: "m" }),
  ]
  for (const text of not) expect(phoneSaid(text), text).toBeUndefined()
})

/** The words `code` could say across the bridge: what stands between
 * double quotes, and each key of a table or a type. */
const quoted = (code: string) => [
  ...code
    .split("\n")
    .flatMap((each) => each.split('"').filter((_, at) => at % 2)),
  ...[...code.matchAll(/\b([A-Za-z_][\w.]*)\??:/g)].map(([, key]) => key!),
]

/** The `type` each message of the door and of a session is told by, from
 * the types generated for the contract. */
function messages(): Set<string> {
  const generated = join(import.meta.dirname, "../src/generated")
  const frames = readdirSync(generated).filter((name) =>
    /^(Client|Device|Door|Engine)Frame\.ts$/.test(name)
  )
  expect(frames).toHaveLength(4)
  return new Set(
    frames.flatMap((name) =>
      [
        ...readFileSync(join(generated, name), "utf8").matchAll(
          /"type": "([^"]+)"/g
        ),
      ].map(([, type]) => type!)
    )
  )
}

test("the bridge names no message and no method of the protocol", () => {
  const types = messages()
  expect(types.size).toBeGreaterThan(10)
  expect(types).toContain("challenge")
  const methods = new Set(Object.keys(DOES))
  expect(methods).toContain("agents.send")
  const code = readFileSync(
    join(import.meta.dirname, "../src/phone.ts"),
    "utf8"
  )
  const said = quoted(code)
  // The check reads the file's own words, so it would see one of theirs.
  expect(said).toContain("sign")
  for (const text of said) {
    expect(types.has(text), `the message ${text}`).toBe(false)
    expect(methods.has(text), `the method ${text}`).toBe(false)
  }
})
