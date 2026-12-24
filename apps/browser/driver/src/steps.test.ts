import { expect, test } from "vitest"
import { goingTo, opening, stepOf } from "./steps"

const tree = `- generic [ref=e1]:
  - button "Greet" [ref=e2]
  - textbox "Name" [ref=e20]: Roma
  - link "${"a very long link that goes on and on and on"}" [ref=e3]`

test("a step names its elements as the last snapshot does, and says no text typed", () => {
  const act = (more: object) => stepOf(tree, { tab: 1, ...more } as never)
  expect(act({ action: "click", ref: "e2" })).toBe('Clicking "Greet"')
  expect(act({ action: "fill", ref: "e20", text: "secret" })).toBe(
    'Typing in "Name"'
  )
  expect(act({ action: "hover", ref: "e3" })).toBe(
    'Pointing at "a very long link that goes on and on an…"'
  )
  expect(act({ action: "drag", ref: "e2", to: "e20" })).toBe(
    'Dragging "Greet" to "Name"'
  )
  expect(act({ action: "press", key: "Enter" })).toBe("Pressing Enter")
  // A file by its name, and how many more.
  const upload = { action: "upload", ref: "e2" }
  expect(act({ ...upload, files: ["/given/1/a/plan.png"] })).toBe(
    'Giving plan.png to "Greet"'
  )
  expect(
    act({ ...upload, files: ["/given/2/b/plan.png", "/b.png", "/c.png"] })
  ).toBe('Giving plan.png and 2 more to "Greet"')
  // Cut between characters, never within one.
  const long = act({ ...upload, files: [`/${"a".repeat(38)}🙂🙂.png`] })
  expect(long).toBe(`Giving ${"a".repeat(38)}🙂… to "Greet"`)
  expect(act({ action: "scroll" })).toBe("Scrolling down")
  // A ref no snapshot named is said as it is.
  expect(act({ action: "click", ref: "e9" })).toBe("Clicking e9")
  expect(stepOf(tree, { tab: 1, text: "Done" })).toBe('Waiting for "Done"')
  expect(stepOf(tree, { tab: 1, url: "/next" })).toBe("Waiting for /next")
})

test("a step that goes somewhere names the site, without www.", () => {
  expect(opening("https://www.github.com/0x1oceanlabs")).toBe(
    "Opening github.com"
  )
  expect(opening()).toBe("Opening a new tab")
  expect(goingTo("http://localhost:5173/x")).toBe("Going to localhost:5173")
  expect(goingTo("back")).toBe("Going back")
})
