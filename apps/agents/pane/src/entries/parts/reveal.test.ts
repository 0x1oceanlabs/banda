// @vitest-environment happy-dom
import { expect, test } from "vitest"
import { revealer } from "./clamp"

test("Find opens both the long text and the table its word is in, and folds them as it goes on (#5915)", () => {
  document.body.innerHTML = `<div data-clamped="" id="text"><p>before</p><div data-table-box="" id="table"><i>here</i></div></div>`
  const show = revealer()
  const open = () =>
    [...document.querySelectorAll("[data-find-open]")].map((one) => one.id)
  const at = (place: string) => {
    const range = document.createRange()
    range.selectNodeContents(document.querySelector(place)!.firstChild!)
    return range
  }
  show(at("i"))
  expect(open()).toEqual(["text", "table"])
  show(at("p"))
  expect(open()).toEqual(["text"])
  show()
  expect(open()).toEqual([])
})
