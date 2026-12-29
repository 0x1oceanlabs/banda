import { readFileSync } from "node:fs"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, test, vi } from "vitest"
import { callLeft, LOOPED, LOOPS, phaseOf } from "../lib/mark-rhythm"
import { shownOf } from "../lib/mark-state"
import type { Listed } from "../pane"
import {
  ArcOrb,
  BandaMark,
  groupState,
  MARK_ORDER,
  type MarkDoing,
  type MarkState,
  stillMark,
  ThreadMark,
} from "./banda-mark"

const colors = {
  body: "#111",
  attention: "#f60",
  destructive: "#e00",
  added: "#0a0",
  woke: "#fc0",
  muted: "#888",
}

/** Every state the mark draws, ADR 0099's seven looks among them. */
const STATES = Object.keys(MARK_ORDER) as MarkState[]

/** The outline a still mark draws in `state`, as its path's `d`. */
const outlineOf = (state: MarkState) => outlineIn(stillMark(state, colors))

/** The outline in a still mark's SVG. */
function outlineIn(still: string): string {
  return /<path d="([^"]+)" mask=/.exec(still)![1]!
}

test("a still mark is one SVG, in its look's colour and eyes", () => {
  const done = stillMark("done", colors)
  expect(done).toMatch(/^<svg xmlns="http:\/\/www.w3.org\/2000\/svg"/)
  expect(done).toContain('fill="#0a0"')
  // Happy eyes are strokes.
  expect(done).toContain('stroke-linecap="round"')

  const asking = stillMark("asking", colors)
  expect(asking).toContain('fill="#f60"')
  expect(asking).toContain("<ellipse")

  // Failed is red, its eyes crossed.
  const failed = stillMark("failed", colors)
  expect(failed).toContain('fill="#e00"')
  expect(failed).toContain('stroke="#000"')

  // Woke rings its two bells, in its yellow.
  const woke = stillMark("woke", colors)
  expect(woke).toContain('fill="#fc0"')
  expect(woke.match(/<path d="M-7 1.5A7 7 0 0 1 7 1.5Z"/g)).toHaveLength(2)
  expect(done).not.toContain("M-7 1.5")

  // Later sleeps in the text's colour, its eyes closed as offline's are;
  // offline sleeps muted, not red (ADR 0099, decision 1).
  const later = stillMark("later", colors)
  expect(later).toContain('fill="#111"')
  const offline = stillMark("offline", colors)
  expect(offline).toContain('fill="#888"')
  expect(offline).not.toContain('fill="#e00"')
  const eyesOf = (still: string) => still.match(/<ellipse[^>]*>/g)
  expect(eyesOf(later)).toHaveLength(2)
  expect(eyesOf(later)).toEqual(eyesOf(offline))
  expect(eyesOf(later)).not.toEqual(eyesOf(stillMark("idle", colors)))

  // At rest it has no eyes at all.
  const rest = stillMark("rest", colors)
  expect(rest).not.toContain("<ellipse")
  expect(rest).not.toContain("stroke=")
})

// ADR 0099, decision 1: both asleep, offline with zz, Later with none.
test("still, offline snores and Later does not", () => {
  const zzOf = (state: MarkState) =>
    stillMark(state, colors).match(/<text[^>]*>z<\/text>/g) ?? []
  expect(zzOf("offline")).toHaveLength(3)
  expect(zzOf("later")).toHaveLength(0)
  // The same pose, in one colour, but for its zz.
  const offline = stillMark("offline", { ...colors, muted: colors.body })
  expect(offline.replace(/<g [^>]*font-family[^>]*>.*?<\/g>/, "")).toBe(
    stillMark("later", colors)
  )
  for (const state of STATES)
    if (state !== "offline") expect(zzOf(state), state).toHaveLength(0)
})

// Live, marks.css's `mark-zz` moves each z from where the mark draws it,
// about that point, so offline's snores rise as marks-final.html's: up and
// to the right, to twice their size, showing then fading. Each starts a
// third of the loop after the last (mark-rhythm.test.ts holds marks.css's
// delays).
test("live, offline's snores rise as the approved mock's do", () => {
  const css = readFileSync(
    new URL("../styles/marks.css", import.meta.url),
    "utf8"
  )
  const [ox, oy] = /\.mark-z \{\s*transform-origin: ([\d.-]+)px ([\d.-]+)px;/
    .exec(css)!
    .slice(1)
    .map(Number) as [number, number]
  const zs = snoresIn(
    renderToStaticMarkup(<BandaMark variant="agent" state="offline" />)
  )
  expect(zs).toHaveLength(3)
  for (const z of zs) {
    // Unseen until the loop shows it, at the foot it grows from.
    expect([z.x, z.y, z.opacity]).toEqual([ox, oy, 0])
    for (const [q, [dx, dy, scale, opacity]] of LOOPS.zz.keys) {
      // The mock's snore at `q` of its loop.
      const mock = [100 + 12 * q, 4 - 24 * q, 8 + 8 * q, Math.sin(Math.PI * q)]
      const drawn = [
        ox + dx! + scale! * (z.x - ox),
        oy + dy! + scale! * (z.y - oy),
        z.size * scale!,
        opacity!,
      ]
      drawn.forEach((value, at) =>
        expect(value, `${q}`).toBeCloseTo(mock[at]!, 3)
      )
    }
  }
  // The mock's loop is 1/0.45 s; marks.css's, 2.2 s.
  expect(LOOPS.zz.period).toBeCloseTo(1 / 0.45, 1)
  expect(LOOPED.offline).toContain("zz")
})

/** An SVG transform as a matrix, `[a b c d e f]`, as SVG writes one. */
type Matrix = readonly [number, number, number, number, number, number]

function times(m: Matrix, n: Matrix): Matrix {
  const [a, b, c, d, e, f] = m
  return [
    a * n[0] + c * n[1],
    b * n[0] + d * n[1],
    a * n[2] + c * n[3],
    b * n[2] + d * n[3],
    a * n[4] + c * n[5] + e,
    b * n[4] + d * n[5] + f,
  ]
}

/** The matrix of a transform of translates, rotates and scales. */
function matrixOf(transform: string): Matrix {
  let m: Matrix = [1, 0, 0, 1, 0, 0]
  for (const [, name, args] of transform.matchAll(/(\w+)\(([^)]*)\)/g)) {
    const [x = 0, y, z] = args!
      .trim()
      .split(/[\s,]+/)
      .map(Number)
    if (name === "translate") m = times(m, [1, 0, 0, 1, x, y ?? 0])
    else if (name === "scale") m = times(m, [x, 0, 0, y ?? x, 0, 0])
    else if (name === "rotate") {
      const a = (x * Math.PI) / 180
      const [cx, cy] = [y ?? 0, z ?? 0]
      m = times(m, [1, 0, 0, 1, cx, cy])
      m = times(m, [Math.cos(a), Math.sin(a), -Math.sin(a), Math.cos(a), 0, 0])
      m = times(m, [1, 0, 0, 1, -cx, -cy])
    } else throw new Error(`no ${name} in a mark`)
  }
  return m
}

const at = (m: Matrix, [x, y]: readonly [number, number]) =>
  [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]] as const

/** Every point a still mark draws, where its box shows it: the hat's
 * outline, woke's bells, as their domes, and each z of a snore, as a box
 * a bold "z" of its size fits in. */
function drawnPoints(still: string): (readonly [number, number])[] {
  const hat = matrixOf(/<g transform="([^"]+)"/.exec(still)![1]!)
  const points = [...outlineIn(still).matchAll(/[ML]([\d.-]+) ([\d.-]+)/g)].map(
    ([, x, y]) => at(hat, [Number(x), Number(y)])
  )
  for (const [, transform] of still.matchAll(
    /<path d="M-7 1.5A7 7 0 0 1 7 1.5Z" transform="([^"]+)"/g
  )) {
    const bell = times(hat, matrixOf(transform!))
    for (let i = 0; i <= 32; i++) {
      const a = (i / 32) * Math.PI
      points.push(at(bell, [7 * Math.cos(a), 1.5 - 7 * Math.sin(a)]))
    }
  }
  for (const [, x, y, size] of still.matchAll(
    /<text x="([\d.-]+)" y="([\d.-]+)" font-size="([\d.]+)"/g
  )) {
    const [left, base, em] = [Number(x), Number(y), Number(size)]
    points.push([left, base], [left + 0.6 * em, base - 0.6 * em])
  }
  return points
}

/** Where a still mark's points lie, least and most, across and down. */
function extent(points: readonly (readonly [number, number])[]) {
  const xs = points.map(([x]) => x)
  const ys = points.map(([, y]) => y)
  return {
    left: Math.min(...xs),
    right: Math.max(...xs),
    top: Math.min(...ys),
    bottom: Math.max(...ys),
  }
}

// ADR 0099, decision 8: a still mark is a picture outside the window,
// where nothing past its box shows: woke's bells, the triangle's tip
// and offline's zz must not be cut.
test("marks.css turns a mark's loops about the point its drawing turns about", () => {
  const css = readFileSync(
    new URL("../styles/marks.css", import.meta.url),
    "utf8"
  )
  const origin = (selector: string) =>
    css
      .split(`${selector} .mark-turn {\n  transform-origin: `)[1]
      ?.split(";")[0]
  const turn = (variant: "agent" | "logo") =>
    renderToStaticMarkup(<BandaMark variant={variant} state="idle" />)
  expect(origin('[data-slot="banda-mark"]')).toBe("76px 22.5px")
  expect(origin('[data-slot="banda-mark"][data-variant="logo"]')).toBe(
    "54px 45px"
  )
  expect(turn("agent")).toContain('data-variant="agent"')
  expect(turn("logo")).toContain('data-variant="logo"')
  // The bar's logo alone is marked so: the sidebar slides out from it.
  expect(turn("logo")).not.toContain("data-logo")
})

test("each look's still drawing fits its box, the hat about its middle", () => {
  for (const state of STATES) {
    const still = stillMark(state, colors)
    const [x, y, size] = /viewBox="([\d.-]+) ([\d.-]+) ([\d.]+) \3"/
      .exec(still)!
      .slice(1)
      .map(Number) as [number, number, number]
    const drawn = extent(drawnPoints(still))
    expect(drawn.left, state).toBeGreaterThanOrEqual(x)
    expect(drawn.right, state).toBeLessThanOrEqual(x + size)
    expect(drawn.top, state).toBeGreaterThanOrEqual(y)
    expect(drawn.bottom, state).toBeLessThanOrEqual(y + size)
    // Two pixels to a unit, as a live mark's box of 56 drew in 112.
    expect(still, state).toContain(`width="${size * 2}" height="${size * 2}"`)
    // The hat's drawn middle is the box's, whatever its look adds, within
    // half a pixel of a mark 16 px across, whose box is 56 units (ADR
    // 0228, decision 4).
    const half = (0.5 * 56) / 16
    const hat = extent(
      drawnPoints(still.replace(/<path d="M-7[^>]*>|<text[^>]*>z<\/text>/g, ""))
    )
    expect(
      Math.abs((hat.left + hat.right) / 2 - (x + size / 2)),
      state
    ).toBeLessThanOrEqual(half)
    expect(
      Math.abs((hat.top + hat.bottom) / 2 - (y + size / 2)),
      state
    ).toBeLessThanOrEqual(half)
  }
})

test("every state has a still pose", () => {
  for (const state of STATES)
    expect(stillMark(state, colors), state).toMatch(/<\/svg>$/)
})

// Shape is state (ADR 0099, decision 1): square, all is calm; circle, work
// goes on; triangle, it asks; octagon, it failed.
test("the looks of one shape draw one outline, and each shape its own", () => {
  const square = outlineOf("idle")
  for (const state of ["rest", "done", "woke", "later", "offline"] as const)
    expect(outlineOf(state), state).toBe(square)
  const shapes = new Set(
    (["idle", "working", "asking", "failed"] as const).map(outlineOf)
  )
  expect(shapes.size).toBe(4)
})

test("failed is a stop sign: eight rounded corners on a circle", () => {
  const points = [
    ...outlineOf("failed").matchAll(/[ML]([\d.-]+) ([\d.-]+)/g),
  ].map(([, x, y]) => [Number(x) - 76, Number(y) - 22.5] as const)
  const far = points.map(([x, y]) => Math.hypot(x, y))
  // Every point is on an arc that rounds a corner: 18.6 out, by 4.2.
  expect(Math.max(...far)).toBeCloseTo(18.6 + 4.2, 1)
  expect(Math.min(...far)).toBeGreaterThan(22.5)
  // The farthest stand at its eight corners, 45° apart, a flat side up.
  const corners = new Set<number>()
  for (const [x, y] of points) {
    if (Math.hypot(x, y) < 22.79) continue
    const angle = ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360
    const corner = (Math.round((angle - 22.5) / 45) + 8) % 8
    expect(Math.abs(angle - (22.5 + 45 * corner)) % 360).toBeLessThan(5)
    corners.add(corner)
  }
  expect([...corners].sort()).toEqual([0, 1, 2, 3, 4, 5, 6, 7])
})

// The window draws the logo before any script runs, as a mask in
// globals.css (`#splash`): its tiles are the logo's, the hat the lower
// tile at the top, turned as the mark's at rest.
test("the logo while the window starts has the logo's tiles", () => {
  const css = readFileSync(
    new URL("../styles/globals.css", import.meta.url),
    "utf8"
  )
  const mask = decodeURIComponent(
    /#splash::before \{[^}]*mask: url\("data:image\/svg\+xml,([^"]+)"\)/.exec(
      css
    )![1]!
  )
  // The tilted hat reaches y = -4.02. Centre the painted bounds
  // (0..100, -4..100) with room for antialiasing on every side.
  expect(mask).toContain("viewBox='-4 -6 108 108'")
  // The first look may change the root font size while the logo shows.
  expect(css).toMatch(/#splash::before \{[^}]*width: \d+px;/)
  const rects = (svg: string, quote: string) =>
    [...svg.matchAll(/<rect([^>]*)>/g)].map(([, attributes]) => {
      const of = (name: string) =>
        new RegExp(`\\b${name}=${quote}([^${quote}]*)`).exec(attributes!)?.[1]
      return {
        x: of("x") ?? "0",
        y: of("y") ?? "0",
        width: of("width"),
        height: of("height"),
        rx: of("rx"),
        transform: of("transform"),
      }
    })
  const [tall, low] = rects(
    renderToStaticMarkup(<BandaMark variant="logo" state="rest" />).replace(
      /<defs>.*<\/defs>/s,
      ""
    ),
    '"'
  )
  expect(rects(mask, "'")).toEqual([
    tall,
    low,
    { ...low!, y: "0", transform: "rotate(-8 54 45)" },
  ])
})

test("a Group's colour, and a lent tab's, is its Agent's state", () => {
  expect(groupState("working")).toBe("working")
  expect(groupState("asking")).toBe("asking")
  expect(groupState("done")).toBe("done")
  expect(groupState("offline")).toBe("failed")
  expect(groupState("idle")).toBeUndefined()
  expect(groupState("rest")).toBeUndefined()
  expect(groupState("later")).toBeUndefined()
})

const listed: Listed = {
  id: "t",
  title: "t",
  mark: "asking",
  changed: 1,
  pane: { kind: "agents.task", args: {} },
}

test("a Thread's mark draws its look when given one, and its mark until then", () => {
  const woke = renderToStaticMarkup(<ThreadMark listed={listed} look="woke" />)
  expect(woke).toContain('data-look="woke"')
  expect(woke).toContain('aria-label="Woke"')
  expect(renderToStaticMarkup(<ThreadMark listed={listed} />)).toContain(
    'data-look="asking"'
  )
  // Open is its own look's name, not a wait for the Person.
  expect(
    renderToStaticMarkup(<ThreadMark listed={listed} look="idle" />)
  ).toContain('aria-label="Open"')
})

// ADR 0099, decision 10: what calls no one weighs less, by the theme's
// tokens; a call keeps its colour, on its Agent.
test("a Thread's mark that calls no one takes its look's weight", () => {
  const svgClass = (look: MarkState) =>
    /<svg[^>]*class="([^"]*)"/.exec(
      renderToStaticMarkup(<ThreadMark listed={listed} look={look} />)
    )![1]!
  expect(svgClass("idle")).toContain("text-mark-open")
  expect(svgClass("working")).toContain("text-mark-working")
  expect(svgClass("later")).toContain("text-mark-later")
  for (const look of ["asking", "failed", "done", "woke", "rest"] as const)
    expect(svgClass(look), look).not.toContain("text-mark-")
})

// ADR 0107, decision 3: the logo at work has its hat in a working Mark's
// blue; a lone Agent's tile is coloured by who draws it, so the bar's
// counts stay grey.
test("the logo's hat at work is a working Mark's, and an Agent's tile alone is not", () => {
  expect(renderToStaticMarkup(<BandaMark state="working" />)).toMatch(
    /<g data-agent[^>]*class="text-mark-working"/
  )
  expect(
    renderToStaticMarkup(<BandaMark variant="agent" state="working" />)
  ).not.toContain("text-mark-working")
})

// ADR 0099, decision 9: the Agent's tile takes the colour; on the logo the
// two tiles under it stay the text's.
test("only the Agent takes its look's colour", () => {
  const logo = renderToStaticMarkup(<BandaMark state="woke" />)
  expect(logo).toMatch(/<g data-agent[^>]*class="text-woke"/)
  expect(logo.match(/<rect x="(0|52)"[^>]*fill="currentColor"/g)).toHaveLength(
    2
  )
  expect(logo).not.toMatch(/<svg[^>]*text-woke/)
  const failed = renderToStaticMarkup(
    <BandaMark variant="agent" state="failed" />
  )
  expect(failed).toMatch(/<g data-agent[^>]*class="text-destructive"/)
  // The engine gone, the logo's hat sleeps muted (ADR 0099, decision 1).
  expect(renderToStaticMarkup(<BandaMark state="offline" />)).toMatch(
    /<g data-agent[^>]*class="text-muted-foreground"/
  )
  // What calls for nothing takes the colour it is drawn in.
  const open = renderToStaticMarkup(<BandaMark variant="agent" state="idle" />)
  expect(open).not.toMatch(/<g data-agent[^>]*class=/)
  // Nor does a call whose colour is turned off, as the bar's counts do.
  const plain = renderToStaticMarkup(
    <BandaMark variant="agent" state="done" tone={false} />
  )
  expect(plain).not.toMatch(/<g data-agent[^>]*class=/)
})

/** A mark's CSS animations, as its motion starts them over. */
type Animations = { currentTime: number | null }[]

/** What a mark's motion writes to and listens on, kept by its parts: each
 * part's attributes, by the selector it was found by and its place. */
function svg(): {
  svg: SVGSVGElement
  /** The SVG's own attributes and style, without a selector. */
  attributes: (selector?: string, at?: number) => Record<string, string>
  animations: Animations
} {
  const parts = new Map<string, Record<string, string>>()
  const animations: Animations = [{ currentTime: 1234 }]
  const part = (key: string) => {
    const attributes: Record<string, string> = {}
    parts.set(key, attributes)
    return {
      setAttribute: (name: string, value: string) => {
        attributes[name] = value
      },
      removeAttribute: (name: string) => {
        delete attributes[name]
      },
      hasAttribute: (name: string) => name in attributes,
      toggleAttribute: (name: string, on: boolean) => {
        if (on) attributes[name] = ""
        else delete attributes[name]
        return on
      },
      style: {
        setProperty: (name: string, value: string) => {
          attributes[name] = value
        },
      },
      getAnimations: () => animations,
      addEventListener: () => {},
      removeEventListener: () => {},
      // A card's mark, 16 px, at the list's top left.
      getBoundingClientRect: () => ({ left: 0, top: 0, width: 16, height: 16 }),
    }
  }
  const element = {
    ...part("svg"),
    querySelector: (selector: string) => part(selector),
    // Two eyes, two lenses and two bells; two lids to an eye; three z's.
    querySelectorAll: (selector: string) =>
      Array.from(
        { length: { "[data-lid]": 4, "[data-zz] text": 3 }[selector] ?? 2 },
        (_, at) => part(`${selector}${at}`)
      ),
  } as unknown as SVGSVGElement
  return {
    svg: element,
    attributes: (selector = "svg", at) =>
      parts.get(at === undefined ? selector : `${selector}${at}`) ?? {},
    animations,
  }
}

/** The four turns a mark's pose is drawn in, as one transform. */
const turnsOf = (drawn: ReturnType<typeof svg>) =>
  ["[data-move]", "[data-turn]", "[data-size]", "[data-spin]"]
    .map((selector) => drawn.attributes(selector).transform)
    .join(" ")

/** Each z a mark snores: where it stands, how big, how much it shows; as
 * an SVG's markup writes them, or as a mark's motion wrote them. */
function snoresIn(mark: string | ReturnType<typeof svg>) {
  const zs =
    typeof mark === "string"
      ? [...mark.matchAll(/<text ([^>]*)>z<\/text>/g)].map(([, attributes]) =>
          Object.fromEntries(
            [...attributes!.matchAll(/([\w-]+)="([^"]*)"/g)].map(
              ([, name, value]) => [name, value]
            )
          )
        )
      : [0, 1, 2].map((at) => mark.attributes("[data-zz] text", at))
  return zs.map((z) => ({
    x: Number(z.x),
    y: Number(z.y),
    size: Number(z["font-size"]),
    opacity: Number(z.opacity),
  }))
}

/** Where a mark's loops start, in seconds, as marks.css reads it. */
const phaseIn = (drawn: ReturnType<typeof svg>) =>
  Number.parseFloat(drawn.attributes()["--mark-phase"]!)

type Seen = (entries: { target: unknown; isIntersecting: boolean }[]) => void

/** The marks' motion afresh, on a clock whose ticks and timers the test
 * runs by hand; with `reduced`, the Person asked for less motion, and with
 * `still`, for none (`html[data-still]`). */
async function motion({ reduced = false, still = false } = {}) {
  vi.resetModules()
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] })
  const asked: ((now: number) => void)[] = []
  vi.stubGlobal("requestAnimationFrame", (run: (now: number) => void) =>
    asked.push(run)
  )
  let seen: Seen = () => {}
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(run: Seen) {
        seen = run
      }
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  )
  vi.stubGlobal("matchMedia", () => ({
    matches: reduced,
    addEventListener: () => {},
    removeEventListener: () => {},
  }))
  vi.stubGlobal("addEventListener", () => {})
  vi.stubGlobal("removeEventListener", () => {})
  // The page's root, which `[motion] off` marks, and Quiet.
  const html = new Set(still ? ["data-still"] : [])
  let changed: (records: { attributeName: string }[]) => void = () => {}
  vi.stubGlobal("document", {
    documentElement: { hasAttribute: (name: string) => html.has(name) },
    hidden: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  })
  vi.stubGlobal(
    "MutationObserver",
    class {
      constructor(run: typeof changed) {
        changed = run
      }
      observe() {}
      disconnect() {}
    }
  )
  const { Animator, glanceAt } = await import("./banda-mark")
  return {
    Animator,
    /** A mark of `variant` on `drawn`, first drawn in `state`, and at
     * work doing `doing`, `held` already or not, on the beat of `beat`;
     * `current`, the open Thread's. */
    mark(
      drawn: ReturnType<typeof svg>,
      state: MarkState,
      {
        variant = "agent",
        news = false,
        beat = "t",
        playful = 0,
        doing = undefined as MarkDoing | undefined,
        held = false,
        current = false,
      } = {}
    ) {
      const mark = new Animator(drawn.svg, variant as "agent" | "logo" | "arc")
      mark.set({ state, doing, held, playful, news, beat, current })
      return {
        mark,
        set: (state: MarkState, doing?: MarkDoing, open = current) =>
          mark.set({ state, doing, held, playful, news, beat, current: open }),
      }
    },
    /** The pointer moves to `x`, `y` over the card of the mark `drawn`,
     * or over none, as the list's listener hears it. */
    point(drawn: ReturnType<typeof svg> | null, x = 0, y = 0) {
      const row = drawn && { querySelector: () => drawn.svg }
      glanceAt({
        target: { closest: () => row },
        clientX: x,
        clientY: y,
      } as unknown as PointerEvent)
    },
    /** The pointer leaves the list. */
    leave: () => glanceAt(null),
    /** Whether the clock asked for a tick. */
    ticking: () => asked.length > 0,
    /** Runs the ticks asked for, a frame apart, at most `most` of them:
     * how many ran. */
    run(most: number) {
      let ran = 0
      while (asked.length && ran < most) {
        vi.advanceTimersByTime(16)
        for (const run of asked.splice(0)) run(performance.now())
        ran++
      }
      return ran
    },
    /** The marks `entries` name come into view, or leave it. */
    seen: (...entries: [ReturnType<typeof svg>, boolean][]) =>
      seen(
        entries.map(([drawn, isIntersecting]) => ({
          target: drawn.svg,
          isIntersecting,
        }))
      ),
    /** The Person turns all motion off, or back on. */
    still(on: boolean) {
      if (on) html.add("data-still")
      else html.delete("data-still")
      changed([{ attributeName: "data-still" }])
    },
    /** The Person turns Quiet on, or it ends (`html[data-quiet]`). */
    quiet(on: boolean) {
      if (on) html.add("data-quiet")
      else html.delete("data-quiet")
      changed([{ attributeName: "data-quiet" }])
    },
  }
}

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

// ADR 0099, decision 4: a mark drawn for the first time starts in its look,
// mid-rhythm, as if it had been there.
test("a first draw plays no news: the mark starts in its look, and its loops are marks.css's", async () => {
  const time = await motion()
  // Each a Thread of its own.
  for (const state of STATES) {
    const drawn = svg()
    const { mark } = time.mark(drawn, state, { beat: state })
    expect(time.ticking(), state).toBe(false)
    expect(drawn.attributes()["data-news"], state).toBeUndefined()
    const shown = shownOf(state)
    expect(drawn.attributes()["data-loop"], state).toBe(
      LOOPED[shown] ? shown : undefined
    )
    expect(drawn.attributes("[data-body]").d, state).toBe(outlineOf(state))
    mark.dispose()
  }
})

test("the Arc keeps its arch through every look and doing on the Agent's beat", async () => {
  const time = await motion()
  const arc = svg()
  const agent = svg()
  const a = time.mark(arc, "idle", { variant: "arc", held: true })
  const b = time.mark(agent, "idle", { held: true })
  const arch = arc.attributes("[data-body]").d
  expect(arch).toBeTruthy()
  expect(arch).not.toBe(agent.attributes("[data-body]").d)
  expect(renderToStaticMarkup(<ArcOrb />)).toContain(`d="${arch}`)
  const same = () => {
    expect(arc.attributes("[data-body]").d).toBe(arch)
    expect(arc.attributes()).toEqual(agent.attributes())
    // All but the step back a triangle takes to stand in the middle,
    // which the arch, no triangle, does not take.
    const beat = (turns: string) =>
      turns.replace(/^translate\(\S+ /, "translate(")
    expect(beat(turnsOf(arc))).toBe(beat(turnsOf(agent)))
  }
  const change = (state: MarkState, doing?: MarkDoing) => {
    a.set(state, doing)
    b.set(state, doing)
    time.run(5)
    same()
    time.run(200)
    same()
  }
  for (const state of STATES) change(state)
  for (const doing of [
    "read",
    "think",
    "search",
    "edit",
    "execute",
    "fetch",
    "reply",
    "other",
    "compacting",
    "stuck",
    "limit",
  ] as const) {
    change("working", doing)
    expect(arc.attributes()["data-doing"]).toBe(doing)
  }
  time.still(true)
  change("asking")
  // The triangle's low eyes would fall into the gap between the feet.
  expect(Number(arc.attributes("[data-eye]", 0).cy)).toBeLessThan(
    Number(agent.attributes("[data-eye]", 0).cy)
  )
  expect(arc.attributes()["data-loop"]).toBeUndefined()
  a.mark.dispose()
  b.mark.dispose()
})

test("only an Arc gets an arch, with its own status colour", () => {
  const listed = { id: "a", mark: "asking" } as const
  const mark = renderToStaticMarkup(
    <ThreadMark listed={{ ...listed, arc: {} }} />
  )
  expect(mark).toContain('data-slot="arc-orb"')
  expect(mark).toContain("text-attention")
  expect(renderToStaticMarkup(<ThreadMark listed={listed} />)).not.toContain(
    "arc-orb"
  )
})

test("a toast's call is news as it is first drawn: done flips and woke arrives, the rest start in their look", async () => {
  const time = await motion()
  const done = svg()
  time.mark(done, "done", { news: true })
  time.run(1)
  expect(done.attributes()["data-news"]).toBe("flip")
  const asking = svg()
  time.mark(asking, "asking", { news: true })
  expect(asking.attributes()["data-news"]).toBeUndefined()
  expect(asking.attributes()["data-loop"]).toBe("asking")
})

test("news hands back to the keyframes: it plays on the clock for its length, then the clock stops and the loops take over", async () => {
  const time = await motion()
  const drawn = svg()
  const { set } = time.mark(drawn, "idle")
  expect(time.ticking()).toBe(false)
  // A new shape leaps into it.
  set("working")
  expect(time.ticking()).toBe(true)
  time.run(1)
  expect(drawn.attributes()["data-news"]).toBe("leap")
  // For 0.6 s, a frame apart, then no more.
  expect(time.run(1000)).toBeLessThan(45)
  expect(time.ticking()).toBe(false)
  const own = drawn.attributes()
  expect(own["data-news"]).toBeUndefined()
  expect(own["data-loop"]).toBe("other")
  expect(own["--mark-phase"]).toMatch(/^-\d+\.\d{3}s$/)
  // Its last drawing is its look between moves, what marks.css moves.
  expect(drawn.attributes("[data-body]").d).toBe(outlineOf("working"))
  expect(turnsOf(drawn)).toBe(
    "translate(0.00 0.00) rotate(-8.00 76 22.5) translate(76 45) scale(1.00 1.00) translate(-76 -45) rotate(0.00 76 22.5)"
  )
  // The same shape blends, once a doing has held its 1.5 s; done flips.
  vi.advanceTimersByTime(1000)
  set("working", "think")
  time.run(1)
  expect(drawn.attributes()["data-news"]).toBe("blend")
  time.run(1000)
  set("done")
  time.run(1)
  expect(drawn.attributes()["data-news"]).toBe("flip")
  time.run(1000)
  expect(time.ticking()).toBe(false)
  expect(drawn.attributes()["data-loop"]).toBe("done")
})

test("woke arrives asleep, stretches, then rings", async () => {
  const time = await motion()
  const drawn = svg()
  const { set } = time.mark(drawn, "later")
  set("woke")
  const stages: (string | undefined)[] = []
  while (time.ticking()) {
    time.run(1)
    const stage = drawn.attributes()["data-news"]
    if (stage !== stages.at(-1)) stages.push(stage)
  }
  expect(stages).toEqual(["asleep", "stretch", undefined])
  expect(drawn.attributes()["data-loop"]).toBe("woke")
  expect(drawn.attributes("[data-bells]").opacity).toBe("1.00")
})

// ADR 0099, decision 2: what an Agent at work does shows for at least
// 1.5 s; one replaced sooner is skipped.
test("a doing that changes after 0.3 s shows after 1.5 s, and one replaced within its wait never shows", async () => {
  const time = await motion()
  const drawn = svg()
  const { set } = time.mark(drawn, "working", { doing: "read" })
  expect(drawn.attributes()["data-doing"]).toBe("read")
  expect(drawn.attributes()["data-loop"]).toBe("read")
  vi.advanceTimersByTime(300)
  set("working", "execute")
  expect(drawn.attributes()["data-doing"]).toBe("read")
  expect(time.ticking()).toBe(false)
  vi.advanceTimersByTime(1199)
  expect(drawn.attributes()["data-doing"]).toBe("read")
  vi.advanceTimersByTime(1)
  expect(drawn.attributes()["data-doing"]).toBe("execute")
  // It blends into the new doing, then hands it to its loops.
  time.run(1)
  expect(drawn.attributes()["data-news"]).toBe("blend")
  time.run(1000)
  expect(drawn.attributes()["data-loop"]).toBe("execute")
  // Edit comes and goes before execute has held 1.5 s: fetch follows it.
  const doings = new Set<string | undefined>()
  set("working", "edit")
  doings.add(drawn.attributes()["data-doing"])
  vi.advanceTimersByTime(200)
  set("working", "fetch")
  for (let ms = 0; ms < 2000; ms += 100) {
    vi.advanceTimersByTime(100)
    doings.add(drawn.attributes()["data-doing"])
  }
  expect([...doings]).toEqual(["execute", "fetch"])
  // A turn that ends shows its end at once, and no doing.
  set("working", "think")
  set("done")
  expect(drawn.attributes()["data-doing"]).toBeUndefined()
  time.run(1000)
  expect(drawn.attributes()["data-loop"]).toBe("done")
  vi.advanceTimersByTime(2000)
  expect(drawn.attributes()["data-loop"]).toBe("done")
})

// A card holds what its Agent does with its words, and its Mark shows
// that at once: one hold, so the two never disagree.
test("a doing its card held already shows at once", async () => {
  const time = await motion()
  const drawn = svg()
  const { set } = time.mark(drawn, "working", { doing: "read", held: true })
  vi.advanceTimersByTime(300)
  set("working", "execute")
  expect(drawn.attributes()["data-doing"]).toBe("execute")
  expect(time.ticking()).toBe(true)
})

test("one Thread keeps one rhythm wherever its mark shows, and each Thread its own", async () => {
  const time = await motion()
  const a = svg()
  time.mark(a, "idle", { beat: "t1" })
  // Drawn a second later, the same Thread's mark starts its loops a second
  // further in, so the two move as one.
  vi.advanceTimersByTime(1000)
  const b = svg()
  time.mark(b, "idle", { beat: "t1" })
  expect(phaseIn(a) - phaseIn(b)).toBeCloseTo(1, 2)
  const other = svg()
  time.mark(other, "idle", { beat: "t2" })
  expect(Math.abs(phaseIn(other) - phaseIn(b))).toBeGreaterThan(0.01)
})

// The list holds a card's node, but a card whose row draws another root
// as it leaves the list is drawn afresh: its mark then moves from the last.
test("a Thread's mark drawn again just as its last went is that mark moved: a new look is news, the same look none", async () => {
  const time = await motion()
  const { mark: working } = time.mark(svg(), "working", { beat: "t1" })
  working.dispose()
  const done = svg()
  time.mark(done, "done", { beat: "t1" })
  time.run(1)
  expect(done.attributes()["data-news"]).toBe("flip")
  time.run(1000)
  expect(done.attributes()["data-loop"]).toBe("done")
  // The same look again, as the sidebar is hidden and shown, or another
  // Thread's, is no news.
  const { mark: asking } = time.mark(svg(), "asking", { beat: "t2" })
  asking.dispose()
  const again = svg()
  time.mark(again, "asking", { beat: "t2" })
  const another = svg()
  time.mark(another, "failed", { beat: "t3" })
  expect(time.ticking()).toBe(false)
  // Nor is a mark drawn a while after its last went.
  const { mark: failed } = time.mark(svg(), "failed", { beat: "t4" })
  failed.dispose()
  vi.advanceTimersByTime(1500)
  const late = svg()
  time.mark(late, "done", { beat: "t4" })
  expect(time.ticking()).toBe(false)
  expect(late.attributes()["data-loop"]).toBe("done")
})

test("out of view its loops wait, and come back on its rhythm; news unseen skips to its end", async () => {
  const time = await motion()
  const drawn = svg()
  const { set } = time.mark(drawn, "idle")
  const before = phaseIn(drawn)
  time.seen([drawn, false])
  expect(drawn.attributes()["data-paused"]).toBe("")
  vi.advanceTimersByTime(5000)
  time.seen([drawn, true])
  expect(drawn.attributes()["data-paused"]).toBeUndefined()
  // Its loops start over, five seconds further on.
  expect(drawn.animations[0]!.currentTime).toBe(0)
  expect(before - phaseIn(drawn)).toBeCloseTo(5, 2)
  time.seen([drawn, false])
  set("asking")
  expect(time.run(1000)).toBe(1)
  expect(drawn.attributes()["data-news"]).toBeUndefined()
  expect(drawn.attributes()["data-loop"]).toBe("asking")
})

// ADR 0099, decision 8.
test("with no motion asked for, a mark draws its look's still pose, and no loop plays", async () => {
  const time = await motion({ still: true })
  const drawn = svg()
  const { set } = time.mark(drawn, "failed")
  time.run(1000)
  expect(time.ticking()).toBe(false)
  expect(drawn.attributes("[data-body]").d).toBe(outlineOf("failed"))
  const still = /<g transform="([^"]+)"/.exec(stillMark("failed", colors))![1]
  expect(turnsOf(drawn)).toBe(still)
  expect(drawn.attributes()["data-loop"]).toBeUndefined()
  // A new look is no news.
  set("woke")
  expect(time.ticking()).toBe(false)
  expect(drawn.attributes("[data-bells]").opacity).toBe("1.00")
  expect(drawn.attributes()["data-loop"]).toBeUndefined()
  // Motion back on, its loops play.
  time.still(false)
  expect(drawn.attributes()["data-loop"]).toBe("woke")
  time.still(true)
  expect(drawn.attributes()["data-loop"]).toBeUndefined()
  // Offline snores still, its zz where a still mark draws them; with
  // motion on, they stand unseen where the SVG drew them, for marks.css's
  // snores to rise from.
  set("offline")
  expect(drawn.attributes("[data-zz]").opacity).toBe("1.00")
  expect(snoresIn(drawn)).toEqual(snoresIn(stillMark("offline", colors)))
  time.still(false)
  expect(drawn.attributes()["data-loop"]).toBe("offline")
  expect(snoresIn(drawn)).toEqual(
    snoresIn(
      renderToStaticMarkup(<BandaMark variant="agent" state="offline" />)
    )
  )
})

test("with less motion asked for, a mark draws its look's still pose", async () => {
  const time = await motion({ reduced: true })
  const drawn = svg()
  const { set } = time.mark(drawn, "asking")
  set("done")
  expect(time.ticking()).toBe(false)
  expect(drawn.attributes()["data-loop"]).toBeUndefined()
  expect(drawn.attributes("[data-glyph]").d).toBe(
    /<path d="([^"]+)" fill="none"/.exec(stillMark("done", colors))![1]
  )
  // Offline snores still, its zz where a still mark draws them.
  set("offline")
  expect(time.ticking()).toBe(false)
  expect(drawn.attributes("[data-zz]").opacity).toBe("1.00")
  expect(snoresIn(drawn)).toEqual(snoresIn(stillMark("offline", colors)))
})

test("the logo at rest wakes for its trick by a timer, not the clock", async () => {
  const time = await motion()
  const { mark: logo } = time.mark(svg(), "rest", {
    variant: "logo",
    playful: 2,
  })
  time.run(1000)
  expect(time.ticking()).toBe(false)
  // Its trick comes within 1.25 times `playful` seconds.
  vi.advanceTimersByTime(2500)
  expect(time.ticking()).toBe(true)
  // It wakes, plays, and is still again.
  expect(time.run(1000)).toBeGreaterThan(60)
  expect(time.ticking()).toBe(false)
  // Gone, it wakes no more.
  logo.dispose()
  vi.advanceTimersByTime(5000)
  expect(time.ticking()).toBe(false)
})

test("the logo at rest sets its timer once, however often another mark ticks", async () => {
  const time = await motion()
  const { mark: logo } = time.mark(svg(), "rest", {
    variant: "logo",
    playful: 30,
  })
  time.run(1000)
  const timers = vi.spyOn(globalThis, "setTimeout")
  // A Thread's news beside it ticks, and the logo, still, with it.
  const { mark, set } = time.mark(svg(), "working")
  set("asking")
  expect(time.run(300)).toBeGreaterThan(20)
  expect(timers).not.toHaveBeenCalled()
  mark.dispose()
  logo.dispose()
})

/** Where `beat`'s rhythm is now, in seconds, as a mark's motion reads it. */
const rhythmOf = (beat: string) =>
  phaseOf(beat, (performance.now() + performance.timeOrigin) / 1000)

/** Where `drawn`'s hat stands, by its outermost turn, at each tick of a
 * glance at the pointer over its card, which moves for `ms` and stops. */
function glancedStands(
  time: Awaited<ReturnType<typeof motion>>,
  drawn: ReturnType<typeof svg>,
  ms: number
) {
  const stands = new Set<string>()
  const start = performance.now()
  while (performance.now() - start < ms || time.ticking()) {
    if (performance.now() - start < ms) time.point(drawn, 300, 8)
    time.run(1)
    stands.add(drawn.attributes("[data-move]").transform!)
  }
  return stands
}

// ADR 0099, decision 5: the open Thread's mark is the same mark without
// its call. marks.css stills its call's groups (`data-calm`), as
// mark-rhythm.test.ts writes it, and the clock draws none of it either.
test("the open Thread's mark plays none of its calls, and its other loops on", async () => {
  const css = readFileSync(
    new URL("../styles/marks.css", import.meta.url),
    "utf8"
  )
  const calm = (look: string, group: string) =>
    `[data-slot="banda-mark"][data-loop="${look}"][data-calm] .${group} {\n  animation-name: none;\n}`
  expect(css).toContain(calm("asking", "mark-move"))
  expect(css).not.toContain(calm("asking", "mark-lid"))
  for (const group of ["mark-move", "mark-turn", "mark-bell", "mark-look"])
    expect(css).toContain(calm("woke", group))
  expect(css).not.toContain(calm("woke", "mark-lid"))

  const time = await motion()
  const open = svg()
  time.mark(open, "asking", { current: true, beat: "open" })
  expect(open.attributes()["data-loop"]).toBe("asking")
  expect(open.attributes()["data-calm"]).toBe("")
  const other = svg()
  time.mark(other, "asking", { beat: "other" })
  expect(other.attributes()["data-calm"]).toBeUndefined()
  // Drawn on the clock, as while it glances, over a whole call and more:
  // the open one stands where it stands, and the other hops.
  expect(glancedStands(time, open, 4600)).toEqual(
    new Set(["translate(-3.00 0.00)"])
  )
  expect(glancedStands(time, other, 4600).size).toBeGreaterThan(1)
})

test("a mark opened mid-hop stops at the end of the call it is in, and one opened between calls at once", async () => {
  const time = await motion()
  const drawn = svg()
  const { set } = time.mark(drawn, "asking")
  // Into a hop.
  while (callLeft("asking", rhythmOf("t")) < 0.3) vi.advanceTimersByTime(50)
  const left = callLeft("asking", rhythmOf("t")) * 1000
  set("asking", undefined, true)
  expect(drawn.attributes()["data-calm"]).toBeUndefined()
  vi.advanceTimersByTime(left - 20)
  expect(drawn.attributes()["data-calm"]).toBeUndefined()
  vi.advanceTimersByTime(40)
  expect(drawn.attributes()["data-calm"]).toBe("")
  expect(time.ticking()).toBe(false)
  // Another Thread opened, between calls: it calls again at once, its
  // loops started over on its rhythm.
  set("asking", undefined, false)
  expect(drawn.attributes()["data-calm"]).toBeUndefined()
  expect(drawn.animations[0]!.currentTime).toBe(0)
  // Opened again before its next call, it is calm at once; and a new look
  // it takes while open is calm from the first, as woke's arrival.
  set("asking", undefined, true)
  expect(drawn.attributes()["data-calm"]).toBe("")
  set("later", undefined, true)
  set("woke", undefined, true)
  time.run(1000)
  expect(drawn.attributes()["data-loop"]).toBe("woke")
  expect(drawn.attributes()["data-calm"]).toBe("")
})

// ADR 0099, decision 6: as the pointer passes a card, its mark's eyes turn
// to it, if awake, on the window's clock, never a loop of its own; 2.5 s
// after the pointer stops, the clock stops and marks.css has it again.
test("an awake mark glances at the pointer over its card until 2.5 s after it stops; one asleep or at work does not", async () => {
  const time = await motion()
  const open = svg()
  time.mark(open, "idle", { beat: "a" })
  const eye = () => Number(open.attributes("[data-eye]", 1).cx)
  const before = eye()
  expect(time.ticking()).toBe(false)
  // Far to its right: its eyes turn as far as they go.
  const start = performance.now()
  time.point(open, 300, 8)
  expect(time.ticking()).toBe(true)
  time.run(30)
  expect(open.attributes()["data-news"]).toBe("glance")
  expect(eye()).toBeCloseTo(before + 3.6, 1)
  time.run(1000)
  // Within a frame.
  expect(Math.abs(performance.now() - start - 2500)).toBeLessThanOrEqual(16)
  expect(open.attributes()["data-news"]).toBeUndefined()
  expect(open.attributes()["data-loop"]).toBe("idle")
  expect(eye()).toBe(before)

  // Asleep, or at work minding its own, it does not.
  for (const state of ["later", "offline", "working"] as const) {
    const drawn = svg()
    time.mark(drawn, state, { beat: state })
    time.point(drawn, 300, 8)
    expect(time.ticking(), state).toBe(false)
  }

  // Off its card, or out of the list, its eyes turn back at once.
  const done = svg()
  time.mark(done, "done", { beat: "d" })
  time.point(done, 300, 8)
  time.run(30)
  time.point(open, 300, 8)
  time.run(1)
  expect(done.attributes()["data-news"]).toBe("glance")
  time.leave()
  expect(time.run(1000)).toBeLessThan(25)
  expect(done.attributes()["data-news"]).toBeUndefined()
  expect(open.attributes()["data-news"]).toBeUndefined()
})

test("with no motion, or less, asked for, no mark glances", async () => {
  for (const asked of [{ still: true }, { reduced: true }]) {
    const time = await motion(asked)
    const drawn = svg()
    time.mark(drawn, "asking")
    time.point(drawn, 300, 8)
    expect(time.ticking(), JSON.stringify(asked)).toBe(false)
  }
})

// ADR 0099, decision 7: Quiet stills every call, as the open Thread's mark
// is still (decision 5): each mark ends the call it is in, and, Quiet over,
// calls again on its own next beat. Nothing is played back.
test("while Quiet is on, no mark calls, and as it ends each calls again on its own next beat", async () => {
  const time = await motion()
  const asks = svg()
  const { set } = time.mark(asks, "asking", { beat: "a" })
  const logo = svg()
  time.mark(logo, "asking", { variant: "logo", beat: "" })
  const working = svg()
  time.mark(working, "working", { beat: "w" })
  // Into a hop: Quiet on, it hops to its end, then stands calm.
  while (callLeft("asking", rhythmOf("a")) < 0.3) vi.advanceTimersByTime(50)
  const left = callLeft("asking", rhythmOf("a")) * 1000
  time.quiet(true)
  expect(asks.attributes()["data-calm"]).toBeUndefined()
  vi.advanceTimersByTime(left + 20)
  expect(asks.attributes()["data-calm"]).toBe("")
  expect(asks.attributes()["data-loop"]).toBe("asking")
  // The logo calls no one either; one at work has no call to end.
  vi.advanceTimersByTime(4400)
  expect(logo.attributes()["data-calm"]).toBe("")
  expect(working.attributes()["data-calm"]).toBe("")
  // A look that comes while Quiet is calm from the first: failed shakes
  // not.
  set("failed")
  time.run(1000)
  expect(asks.attributes()["data-loop"]).toBe("failed")
  expect(asks.attributes()["data-calm"]).toBe("")
  expect(time.ticking()).toBe(false)

  // Quiet over mid-call, it waits for that call's end, and plays none of
  // it: its next call is on its own beat.
  while (callLeft("failed", rhythmOf("a")) < 0.3) vi.advanceTimersByTime(50)
  const rest = callLeft("failed", rhythmOf("a")) * 1000
  time.quiet(false)
  expect(asks.attributes()["data-calm"]).toBe("")
  vi.advanceTimersByTime(rest - 20)
  expect(asks.attributes()["data-calm"]).toBe("")
  vi.advanceTimersByTime(40)
  expect(asks.attributes()["data-calm"]).toBeUndefined()
  expect(callLeft("failed", rhythmOf("a"))).toBe(0)
  expect(time.ticking()).toBe(false)
  vi.advanceTimersByTime(4400)
  expect(logo.attributes()["data-calm"]).toBeUndefined()
})

test("the open Thread's mark stays calm as Quiet ends", async () => {
  const time = await motion()
  const open = svg()
  time.mark(open, "asking", { current: true, beat: "o" })
  time.quiet(true)
  vi.advanceTimersByTime(4400)
  expect(open.attributes()["data-calm"]).toBe("")
  time.quiet(false)
  vi.advanceTimersByTime(4400)
  expect(open.attributes()["data-calm"]).toBe("")
})

test("a working Thread's Mark shows a failed sub-agent as a red satellite, and only while it works (ADR 0103, decision 13)", () => {
  const failed: Listed = {
    ...listed,
    mark: "working",
    subagents: { working: 2, failed: 1 },
  }
  const red = renderToStaticMarkup(<ThreadMark listed={failed} />)
  expect(red).toContain('data-satellite="failed"')
  expect(red).toContain("var(--destructive)")
  expect(
    renderToStaticMarkup(<ThreadMark listed={failed} look="done" />)
  ).not.toContain('data-satellite="failed"')
  const none = { ...failed, subagents: { working: 2, failed: 0 } }
  expect(renderToStaticMarkup(<ThreadMark listed={none} />)).not.toContain(
    'data-satellite="failed"'
  )
})

test("the logo's lower tile takes the class it is given, and the others none", () => {
  const drawn = renderToStaticMarkup(<BandaMark tile="fill-channel-dev" />)
  expect(drawn).toMatch(/<rect x="52"[^>]*class="fill-channel-dev"/)
  expect(drawn.match(/fill-channel-dev/g)).toHaveLength(1)
})
