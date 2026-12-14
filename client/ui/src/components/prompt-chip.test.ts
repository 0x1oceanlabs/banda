// @vitest-environment happy-dom
import { Editor } from "@tiptap/core"
import Document from "@tiptap/extension-document"
import Paragraph from "@tiptap/extension-paragraph"
import Text from "@tiptap/extension-text"
import { expect, test } from "vitest"
import { Chip } from "./prompt-chip"

test("a chip is drawn outside the editor's view, as a copy, a drag or a send draws it, writing what it points at (#495)", () => {
  const editor = new Editor({
    extensions: [Document, Paragraph, Text, Chip],
    content: {
      type: "doc",
      content: [
        {
          type: "paragraph",
          content: [
            { type: "text", text: "read " },
            { type: "chip", attrs: { kind: "file", value: "/tmp/note.txt" } },
          ],
        },
      ],
    },
  })
  const html = editor.getHTML()
  expect(html).toContain(
    '<span data-chip="file" data-value="/tmp/note.txt">@/tmp/note.txt</span>'
  )
  // As ProseMirror serializes a copy or a drag.
  const { doc } = editor.state
  const copied = editor.view.serializeForClipboard(doc.slice(0))
  expect(copied.dom.querySelector("[data-chip]")?.textContent).toBe(
    "@/tmp/note.txt"
  )
  // And read back as the same chip.
  editor.commands.setContent(html)
  expect(editor.getJSON()).toMatchObject({
    content: [
      { content: [{}, { type: "chip", attrs: { value: "/tmp/note.txt" } }] },
    ],
  })
  editor.destroy()
})
