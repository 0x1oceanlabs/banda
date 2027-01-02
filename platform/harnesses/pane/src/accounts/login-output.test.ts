import { expect, test } from "vitest"
import { loginOutput, devicePrompt } from "./login-output"

test("Claude's OSC link and colours leave one usable verification URL", () => {
  const link = "https://claude.com/cai/oauth/authorize?code=true&state=test"
  const output = `\u001b[32mVisit: \u001b]8;;${link}\u0007${link}\u001b]8;;\u0007\u001b[0m\nPaste code here >`
  expect(loginOutput(output)).toEqual({
    text: `Visit: ${link}\nPaste code here >`,
    links: [link],
  })
  expect(
    loginOutput(`\u001b]8;;${link}\u001b\\${link}\u001b]8;;\u001b\\`).links
  ).toEqual([link])
})

test("a device prompt pairs a complete code with one HTTPS page", () => {
  const page = "https://login.example/device"
  const first = `1. Sign in\r\n   \x1b[94m${page}\x1b[0m\r\n2. Enter this one-time code (expires soon)\r\n   `
  const read = (output: string) => devicePrompt(loginOutput(output))
  expect(read(first)).toBeUndefined()
  expect(read(first + "WARNING\n")).toBeUndefined()
  expect(
    read(page + "?code=TEST-1234\nDevice code: TEST-1234\n")
  ).toBeUndefined()
  expect(read(first + "TEST-12")).toBeUndefined()
  expect(read(first + "\x1b[94mTEST-1234\x1b[0m\r\n")).toEqual({
    code: "TEST-1234",
    host: "login.example",
    link: page,
  })
  expect(read(page + "\nDevice code: ABCD1234\n")?.code).toBe("ABCD1234")
  expect(read(page + "\nEnter device code: ABCD-1234\n")?.code).toBe(
    "ABCD-1234"
  )
  for (const entry of [
    "https://user@login.example/device",
    "http://login.example/device",
    "https://localhost:1455/device",
    "https://127.0.0.1/device",
    "https://login.example/device?redirect_uri=http%3A%2F%2Flocalhost%3A1455",
    "https://login.example\\@other.example",
    "https://login.example/device\nhttps://second.example/",
  ])
    expect(read(entry + "\nDevice code: TEST-1234\n")).toBeUndefined()
  expect(read(page + "\nTEST-1234\n")).toBeUndefined()
  expect(read(first + "TEST-1234\nDevice code: DEMO-4567\n")).toBeUndefined()
})

test("Grok Build device login pairs its user_code link and confirmation code", () => {
  const link = "https://accounts.x.ai/oauth2/device?user_code=DTT9-MKKY"
  const output = [
    "",
    "To sign in, open this URL in your browser:",
    "",
    `  ${link}`,
    "",
    "  (Could not open browser automatically — open the URL above manually.)",
    "",
    "Confirm this code in your browser:",
    "",
    "  DTT9-MKKY",
    "",
    "\x1b[90mOnly continue with a code you requested. Don't share it with anyone.\x1b[0m",
    "",
    "Waiting for authorization...",
    "",
  ].join("\r\n")
  expect(devicePrompt(loginOutput(output))).toEqual({
    code: "DTT9-MKKY",
    host: "accounts.x.ai",
    link,
  })
  expect(
    devicePrompt(
      loginOutput(
        "https://accounts.x.ai/oauth2/device?user_code=OTHER-1234\nConfirm this code in your browser:\n\n  DTT9-MKKY\n"
      )
    )
  ).toBeUndefined()
  expect(
    devicePrompt(
      loginOutput(
        "https://accounts.x.ai/oauth2/device?user_code=DTT9-MKKY&user_code=OTHER-1234\nConfirm this code in your browser:\n\n  DTT9-MKKY\n"
      )
    )
  ).toBeUndefined()
  expect(
    devicePrompt(
      loginOutput(
        "https://accounts.x.ai/oauth2/device?user_code=DTT9%2DMKKY\nConfirm this code in your browser:\n\n  DTT9-MKKY\n"
      )
    )
  ).toBeUndefined()
  expect(
    devicePrompt(
      loginOutput(
        "https://accounts.x.ai/oauth2/device?user_code=DTT9-MKKY&other=DTT9-MKKY\nConfirm this code in your browser:\n\n  DTT9-MKKY\n"
      )
    )
  ).toBeUndefined()
  expect(
    devicePrompt(
      loginOutput(
        "https://accounts.x.ai/oauth2/device\nThen enter this code:\n\n  DTT9-MKKY\n"
      )
    )
  ).toEqual({
    code: "DTT9-MKKY",
    host: "accounts.x.ai",
    link: "https://accounts.x.ai/oauth2/device",
  })
})
