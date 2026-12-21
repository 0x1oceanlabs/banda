/**
 * Settings → Agents' accounts (ADR 0093, decisions 6 and 9): a card per
 * account, by Harness, with its plan, its limits and what Banda knows of
 * it. The words and sums here are plain data, so plain tests cover them.
 */
import type { Engine } from "@banda/contract"
import type {
  AccountKind,
  AccountList,
  HarnessView,
  Limits,
  LimitWindow,
  SignedInAs,
  StartRole,
} from "@banda/contract/harnesses"
import { DAY, ago } from "@banda/ui/lib/words"
import { groupedByHarness, harnessTitle } from "@banda/ui/hooks/use-harnesses"

/** The entries by Harness, each Harness where its first entry stands,
 * with the name its group shows, as their machine says it. */
export function groupsOf(
  answer: Pick<AccountList, "accounts" | "harnesses">
): { harness: string; name: string; accounts: HarnessView[] }[] {
  return groupedByHarness(answer.accounts).map(([harness, accounts]) => ({
    harness,
    accounts,
    name: harnessTitle(answer, harness),
  }))
}

/** A gateway the Add account step knows (ADR 0078, decision 1): its
 * address for each Harness that speaks to it, Anthropic's API for Claude
 * Code and OpenAI's Responses API for Codex. */
export interface Gateway {
  id: string
  name: string
  urls: Readonly<Partial<Record<string, string>>>
}

const GATEWAYS: readonly Gateway[] = [
  {
    id: "openrouter",
    name: "OpenRouter",
    urls: {
      claude: "https://openrouter.ai/api",
      codex: "https://openrouter.ai/api/v1",
    },
  },
  {
    id: "zai",
    name: "z.ai",
    urls: { claude: "https://api.z.ai/api/anthropic" },
  },
  {
    id: "kimi",
    name: "Kimi",
    urls: { claude: "https://api.moonshot.ai/anthropic" },
  },
  {
    id: "litellm",
    name: "LiteLLM",
    urls: {
      claude: "http://localhost:4000",
      codex: "http://localhost:4000/v1",
    },
  },
]

/** The gateways `harness` speaks to, and one of the Person's own, which
 * has no address yet. */
export function gatewaysOf(harness: string): readonly Gateway[] {
  return [
    ...GATEWAYS.filter((gateway) => gateway.urls[harness]),
    { id: "gateway", name: "Gateway", urls: {} },
  ]
}

/** How an account pays, as its page says it. */
export const KIND_WORDS: Readonly<Record<AccountKind, string>> = {
  subscription: "Subscription",
  api: "API key",
  gateway: "Gateway",
}

/** The plan and email a card shows under the name: the limits' plan, else
 * what the Harness calls the sign-in, and the email of either. */
export function whoWords(
  limits: Limits | undefined,
  who: SignedInAs | undefined
): string | undefined {
  const signedIn = who?.signed_in ? who : undefined
  const plan = limits?.plan ?? signedIn?.label
  const email = signedIn?.email ?? limits?.email
  return [plan, email].filter(Boolean).join(" · ") || undefined
}

/** The windows a card shows: the account's own two, which come first,
 * before those of one model. */
export function cardWindows(limits: Limits | undefined): LimitWindow[] {
  return limits?.windows.slice(0, 2) ?? []
}

/** "1 Thread", "No Threads". */
export function threadsWords(threads: number): string {
  if (threads === 0) return "No Tasks"
  return `${threads} Task${threads === 1 ? "" : "s"}`
}

/** When an account was last used: "Used now", "Used 2h ago", "Used
 * Nov 2"; "Not used yet" for one no turn ran on. */
export function lastWords(last: number | undefined, now: number): string {
  if (last === undefined) return "Not used yet"
  const when = ago(last, now)
  if (when === "now") return "Used now"
  return now - last < 7 * DAY ? `Used ${when} ago` : `Used ${when}`
}

/** Chooses where a new Thread starts, or where it starts while that one
 * is out; with no account, takes the choice back. */
export function pickStart(
  engine: Engine,
  role: StartRole,
  id: string | undefined
): Promise<string[]> {
  return engine
    .command("harnesses.set_start", {
      role,
      ...(id !== undefined && { harness: id }),
    })
    .then(() => [])
}

/** Add a built-in offered by this machine, from Settings or first setup.
 * The machine reports its new entry through list_changed. */
export function addBuiltIn(engine: Engine, id: string): Promise<string[]> {
  return engine
    .command("keys.settings_set", {
      file: "harnesses.toml",
      key: "harness." + id + ".enabled",
      value: "true",
    })
    .then(() => [])
}

/** Configured Agents and the built-ins this machine offers to add. */
export function catalog(
  answer: Pick<AccountList, "accounts" | "harnesses" | "available">
) {
  return [
    ...groupsOf(answer).map((group) => ({
      ...group,
      entry: group.accounts[0]!,
      available: false,
    })),
    ...(answer.available ?? []).map((entry) => ({
      harness: entry.harness,
      name: entry.name,
      entry,
      accounts: [],
      available: true,
    })),
  ]
}

/** Keep each machine as the owner of its Accounts, even for equal IDs. */
export function byAgent<
  T extends {
    answer: Pick<AccountList, "accounts" | "harnesses" | "available">
  },
>(machines: readonly T[]) {
  return groupedByHarness(
    machines.flatMap((target) =>
      catalog(target.answer).map((group) => ({ ...group, target }))
    )
  )
}
