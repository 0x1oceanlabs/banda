import type { ProjectId } from "@banda/contract"
import type { Runs } from "../pane"
import { expect, test } from "vitest"
import type { Engine } from "@banda/contract"
import { type LinkClaim, linksOf, namedBy, ordered } from "./claims"

const R1 = "r1" as ProjectId

/** The browser's claim, as its module makes it: every page, asked last. */
const BROWSER: LinkClaim = {
  claims: () => true,
  action: "browser.open",
  rest: true,
}

/** A Pane's links, its acts answered as the router would. */
function links(answers: Record<string, Runs>, claims = [BROWSER]) {
  const ran: [string, unknown][] = []
  return {
    ran,
    links: linksOf(
      {
        run: (action, args) => ran.push([action, args]),
        runs: (what) =>
          typeof what === "string" && answers[what]
            ? answers[what]!
            : { runs: true },
      },
      R1,
      claims
    ),
  }
}

const NOT_ON_ARC: Runs = { runs: false, why: "Not on arc yet" }

test("on this machine a link opens in Banda's browser, and with Ctrl in this device's", () => {
  const { links: on, ran } = links({})
  on.open("https://a.test/", false)
  on.open("https://a.test/", true)
  expect(ran).toEqual([
    ["browser.open", { address: "https://a.test/", project: R1 }],
    ["link.open", { url: "https://a.test/" }],
  ])
  expect(on.inBanda("https://a.test/")).toBe(true)
  expect(on.title("https://a.test/")).toMatch(/Click to open in Banda/)
})

test("on another machine a public link goes to this device's browser through the router, and says so", () => {
  const { links: on, ran } = links({ "browser.open": NOT_ON_ARC })
  on.open("https://a.test/", false)
  expect(ran).toEqual([["link.open", { url: "https://a.test/" }]])
  expect(on.inBanda("https://a.test/")).toBe(false)
  expect(on.opensHere("https://a.test/")).toBe(true)
  expect(on.title("https://a.test/")).toMatch(/^https:\/\/a\.test\/\nOpens in /)
})

test("an address of that machine's own says whose it is", () => {
  const { links: on } = links({
    "browser.open": NOT_ON_ARC,
    "link.open": { runs: false, why: "localhost:3000 is arc's" },
  })
  expect(on.opensHere("http://localhost:3000/")).toBe(false)
  expect(on.title("http://localhost:3000/")).toBe("localhost:3000 is arc's")
})

test("where no window runs actions, nothing opens in Banda", () => {
  const on = linksOf({}, R1, [BROWSER])
  expect(on.inBanda("https://a.test/")).toBe(false)
  on.open("https://a.test/", false)
})

/** An App's claim on a pull request's address, as `pulls` makes it. */
const PULLS: LinkClaim = {
  claims: (url) => url.pathname.includes("/pull/"),
  action: "pulls.open",
}
const PR = "https://github.com/o/r/pull/7"

test("a link an App claims opens in that App, and with Ctrl in this device's", () => {
  const { links: on, ran } = links({}, ordered([BROWSER, PULLS]))
  on.open(PR, false)
  on.open(PR, true)
  on.open("https://a.test/", false)
  expect(ran).toEqual([
    ["pulls.open", { address: PR, project: R1 }],
    ["link.open", { url: PR }],
    ["browser.open", { address: "https://a.test/", project: R1 }],
  ])
  expect(on.inBanda(PR)).toBe(true)
  expect(on.title(PR)).toMatch(/Click to open in Banda/)
})

test("a claim whose action runs not in that Project opens as any link", () => {
  const { links: on, ran } = links(
    { "pulls.open": NOT_ON_ARC, "browser.open": NOT_ON_ARC },
    ordered([BROWSER, PULLS])
  )
  on.open(PR, false)
  expect(ran).toEqual([["link.open", { url: PR }]])
  expect(on.inBanda(PR)).toBe(false)
})

test("a bare word has the address the claim whose own it is says, all of a reply's asked at once, each claim apart", async () => {
  const asked: string[][] = []
  const numbers: LinkClaim = {
    ...PULLS,
    names: {
      own: (word) => word.startsWith("#"),
      ask: async (words) => {
        asked.push(words)
        return words.map((word) => (word === "#7" ? PR : null))
      },
    },
  }
  const shas: LinkClaim = {
    claims: () => false,
    action: "git.code",
    names: {
      own: (word) => word === "4c69e82",
      ask: async (words) => {
        asked.push(words)
        return words.map((word) => `${PR}/commits/${word}`)
      },
    },
  }
  const fails: LinkClaim = {
    claims: () => false,
    action: "x.open",
    names: {
      own: (word) => word === "X-1",
      ask: async () => {
        throw new Error("its engine is away")
      },
    },
  }
  const named = namedBy([BROWSER, fails, numbers, shas], {
    project: R1,
    engine: {} as Engine,
  })
  expect(
    await Promise.all(["#7", "4c69e82", "#8", "#7", "X-1", "word"].map(named))
  ).toEqual([PR, `${PR}/commits/4c69e82`, null, PR, null, null])
  expect(asked).toEqual([["#7", "#8"], ["4c69e82"]])
})
