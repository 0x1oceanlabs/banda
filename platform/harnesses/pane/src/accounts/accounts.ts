/**
 * Settings → Agents' accounts (ADR 0093, decisions 6 and 9): a card per
 * account, by Harness, with its plan, its limits and what Banda knows of
 * it. The words and sums here are plain data, so plain tests cover them.
 */
import type { Engine, Refusal } from "@banda/contract"
import type {
  Accounted,
  AccountKind,
  AccountList,
  HarnessView,
  Limits,
  LimitWindow,
  SignedInAs,
  StartRole,
  StartsOn,
} from "@banda/contract/harnesses"
import { stopWords, usedOf } from "@banda/ui/hooks/use-starts-on"
import { awaiting, percent } from "../limits"
import { clock } from "@banda/core/react"
import type { Live } from "@banda/ui/hooks/use-live"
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

/** Why an Account does not start, as `read` of who is signed in to it says,
 * which starts it. None where the engine did not let this Person ask
 * (#3804): that says nothing of the Account. */
export function startFailed(read: Live<Accounted>): Refusal | undefined {
  return read.state === "refused" && read.refusal.code !== "forbidden"
    ? read.refusal
    : undefined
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
 * what the Harness calls the sign-in, and the email of either, unless the
 * engine says that the Harness reports a different account's. */
export function whoWords(
  limits: Limits | undefined,
  who: SignedInAs | undefined
): string | undefined {
  const signedIn = who?.signed_in ? who : undefined
  const plan = limits?.plan ?? signedIn?.label
  const email = signedIn?.email_of_another
    ? "email not known"
    : (signedIn?.email ?? limits?.email)
  return [plan, email].filter(Boolean).join(" · ") || undefined
}

/** The selected machine groups one subscription's limits under the first
 * entry. Only the ids it lists share those windows (ADR 0055). */
export function limitsFor(limits: readonly Limits[], id: string) {
  return limits.find((l) => l.harness === id || l.also?.includes(id))
}

export function limitNote(limits: Limits | undefined, id: string) {
  if (!limits) return "Limits unavailable"
  const notes: string[] = []
  if (limits.harness !== id) notes.push(`Shares limits with ${limits.name}`)
  if (limits.failed)
    notes.push(
      limits.windows.length
        ? "Last known limits · Update failed"
        : "Limits unavailable · Update failed"
    )
  else if (!limits.windows.length)
    notes.push(
      limits.note ||
        (limits.read_at === undefined
          ? "Checking limits…"
          : "No limits reported")
    )
  return notes.join(" · ") || undefined
}

/** A member's account can start their own work, but cannot be chosen
 * for the whole machine. */
export function machineAccounts(accounts: readonly HarnessView[]) {
  return accounts.filter((one) => one.enabled && !one.person)
}

/** Whether Banda looked for the limits of the subscription new Tasks fall
 * back on and has none to show, as its card says too; one it is reading is
 * not so. What it failed to read of the default, which is out, says
 * nothing of the fallback, though both share the account. */
function unknown(
  starts: StartsOn,
  kind: AccountKind,
  limits: readonly Limits[]
) {
  const reading = limitsFor(limits, starts.id)
  if (kind !== "subscription" || reading?.harness === starts.default)
    return false
  return !reading || (!!reading.failed && !reading.windows.length)
}

/** Describe the engine's choice, including a member's own starting
 * account. A missing reading never tells us who is signed in; `limits` are
 * none until the machine answered them. */
export function startSummary(
  starts: StartsOn,
  accounts: readonly HarnessView[],
  chosen: Pick<AccountList, "default" | "fallback">,
  limits: readonly Limits[] | undefined
) {
  const name = (id: string) => accounts.find((one) => one.id === id)?.name ?? id
  const { out } = starts
  const current = name(starts.id)
  if (!out) return { title: `New Tasks start on ${current}` }
  const primary = name(starts.default)
  const stop = out.signed_out ? undefined : stopWords(out.account)
  const reset =
    out.until === undefined ? "" : ` The limit resets at ${clock(out.until)}.`
  const why = out.signed_out
    ? `Banda couldn’t find a sign-in for ${primary}.`
    : stop
      ? `${primary}’s account ${stop.is}.`
      : `${primary} reached its limit.${reset}`
  if (starts.fallback) {
    const kind = accounts.find((one) => one.id === starts.id)?.kind
    const blind = kind && limits && unknown(starts, kind, limits)
    const back = stop
      ? " New Tasks try it again after a while, or once a turn on it goes through."
      : ""
    const detail = `${why}${back}${blind ? ` ${current}’s limits are not known.` : ""}`
    return { title: `New Tasks start on ${current}`, detail }
  }
  const title = `New Tasks stay on ${current}`
  if (starts.default !== chosen.default)
    return { title, detail: why + " No fallback is ready." }
  if (!chosen.fallback) return { title, detail: why + " No fallback selected." }
  const reading = limits && limitsFor(limits, starts.default)
  if (
    !out.signed_out &&
    reading &&
    reading === limitsFor(limits, chosen.fallback)
  )
    return {
      title,
      detail: stop
        ? `${why} ${name(chosen.fallback)} is on the same account.`
        : `Both accounts share the same limit.${reset}`,
    }
  return {
    title,
    detail: why + ` Check the sign-in and limits for ${name(chosen.fallback)}.`,
  }
}

/** Once a window resets the engine permits work again, but its new
 * usage has not been measured yet. */
export function measured(window: LimitWindow, now: number) {
  return awaiting(window, now) ? undefined : usedOf(window, now)
}

/** A short window with room must not hide a spent weekly one. */
export function limitPreview(limits: Limits, now: number) {
  let fullest: { label: string; used: number } | undefined
  for (const window of limits.windows) {
    const used = measured(window, now)
    if (used !== undefined && (!fullest || used > fullest.used))
      fullest = { label: window.label, used }
  }
  return fullest
    ? `${fullest.label} · ${percent(fullest.used)}`
    : "Awaiting update"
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

/** Why the Person may not change the Account `id` of `answer`, in the
 * engine's words; none where they may, and from an older engine, which
 * says no at the change. Without it, `answer.refused` says so of what is
 * the machine's: where new Tasks start, and what is added. */
export const refusedOf = (
  answer: Pick<AccountList, "refused">,
  id: string
): string | undefined =>
  answer.refused?.accounts.includes(id) ? answer.refused.why : undefined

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
