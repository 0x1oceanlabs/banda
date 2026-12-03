import { expect, test } from "vitest"
import { folderWords, worksWords } from "./WorksIn"

test("the line says where a new Task will work, by its Project's name", () => {
  expect(worksWords(false, "banda")).toBe("Works in banda's folder")
  expect(worksWords(false, "Docs")).toBe("Works in Docs's folder")
  expect(worksWords(false, undefined)).toBe("Works in the Project's folder")
  expect(worksWords(false, "  ")).toBe("Works in the Project's folder")
  expect(worksWords(true, "banda")).toBe("Works in a copy of its own")
  expect(folderWords("site")).toBe("site's folder")
})
