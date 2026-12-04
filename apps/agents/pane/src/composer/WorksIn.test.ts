import { expect, test } from "vitest"
import { folderWords, usualWords, worksWords } from "./WorksIn"

test("the line says where a new Task will work, by its Project's name", () => {
  expect(worksWords(false, "banda")).toBe("Works in banda's folder")
  expect(worksWords(false, "Docs")).toBe("Works in Docs's folder")
  expect(worksWords(false, undefined)).toBe("Works in the Project's folder")
  expect(worksWords(false, "  ")).toBe("Works in the Project's folder")
  expect(worksWords(true, "banda")).toBe("Works in a copy of its own")
  expect(folderWords("site")).toBe("site's folder")
})

test("the menu's foot says how the Project's new Tasks start", () => {
  expect(usualWords(false, "banda")).toBe(
    "New Tasks in banda start in its folder"
  )
  expect(usualWords(true, "banda")).toBe("New Tasks in banda start in a copy")
  expect(usualWords(true, undefined)).toBe("New Tasks here start in a copy")
})
