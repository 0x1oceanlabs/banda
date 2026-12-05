// The echo App's MCP server: MCP on stdin and stdout, a line a message.
// Banda starts one of it on a machine, in the App's folder, and asks it
// for its tools as the App is installed.
import { createInterface } from "node:readline"

const text = (text) => ({ content: [{ type: "text", text }] })
const noParams = { type: "object", properties: {} }
let counted = 0

const tools = {
  say: {
    description: "Says back the words it is given.",
    inputSchema: {
      type: "object",
      properties: { words: { type: "string", description: "What to say." } },
      required: ["words"],
    },
    annotations: { readOnlyHint: true },
    call: ({ words }) => text(`You said: ${words}`),
  },
  count: {
    description: "Counts one more, and says how many it has counted.",
    inputSchema: noParams,
    call: () => text(String(++counted)),
  },
  fail: {
    description: "Fails, in its own words.",
    inputSchema: noParams,
    call: () => ({ ...text("It is not to be had."), isError: true }),
  },
  // No tool's name for an Agent: Banda leaves it out.
  "not.a.name": {
    description: "A tool whose name has a dot.",
    inputSchema: noParams,
    call: () => text("never"),
  },
}

const methods = {
  initialize: ({ protocolVersion }) => ({
    protocolVersion,
    capabilities: { tools: {} },
    serverInfo: { name: "echo", version: "0.1.0" },
  }),
  "tools/list": () => ({
    tools: Object.entries(tools).map(([name, { call, ...tool }]) => ({
      name,
      ...tool,
    })),
  }),
  "tools/call": ({ name, arguments: args }) => {
    if (!tools[name]) throw new Error(`Unknown tool: ${name}`)
    return tools[name].call(args ?? {})
  },
}

const say = (message) =>
  process.stdout.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`)

createInterface({ input: process.stdin }).on("line", (line) => {
  const { id, method, params } = JSON.parse(line)
  // A notification has no id, and no answer.
  if (id === undefined) return
  try {
    if (!methods[method]) throw new Error(`Method not found: ${method}`)
    say({ id, result: methods[method](params ?? {}) })
  } catch (error) {
    say({ id, error: { code: -32602, message: error.message } })
  }
})
