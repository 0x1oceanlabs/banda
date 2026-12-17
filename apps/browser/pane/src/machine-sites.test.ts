import type { SettingsRead } from "@banda/contract/settings"
import { expect, test } from "vitest"
import { sitesOf } from "./machine-sites"

/** A machine's file as its engine read it, saying `values`. */
const said = (file: string, values: SettingsRead["values"]) => ({
  [file]: { file, path: file, values, keyed: {}, problems: [], rev: "1" },
})

test("the sites are the machine's browser.toml's, each allowed or denied, and none where it says none or a rule Banda does not know", () => {
  expect(
    sitesOf(
      said("browser.toml", {
        tabs: "top",
        sites: { "github.com": "allow", "gitlab.com": "deny", "x.com": "ask" },
      })
    )
  ).toEqual({ "github.com": "allow", "gitlab.com": "deny" })
  expect(sitesOf(said("browser.toml", { tabs: "top" }))).toEqual({})
  expect(sitesOf(said("browser.toml", undefined))).toEqual({})
})

test("till browser.toml is read, the sites are not known, which is not none", () => {
  expect(sitesOf({})).toBeUndefined()
  expect(
    sitesOf(said("agents.toml", { sites: { "github.com": "allow" } }))
  ).toBeUndefined()
})
