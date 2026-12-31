import { useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type {
  HarnessView,
  Limits,
  LoginElsewhere,
} from "@banda/contract/harnesses"
import { tomlOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@banda/ui/components/card"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@banda/ui/components/field"
import { Emblem } from "@banda/ui/components/emblem"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@banda/ui/components/select"
import { Input } from "@banda/ui/components/input"
import { Keyed } from "@banda/ui/components/setting-row"
import { Spinner } from "@banda/ui/components/spinner"
import { useAccountList } from "@banda/ui/hooks/use-harnesses"
import { useWrite } from "@banda/ui/hooks/use-write"
import { CircleAlertIcon, CircleCheckIcon, PlusIcon } from "lucide-react"
import {
  type StartsOn,
  useLimitsNow,
  useAgentsTold,
  useStartsOn,
} from "@banda/ui/hooks/use-starts-on"
import { wordsOf } from "./sign-in"
import { type Open, Problem } from "./SignIn"
import { AgentDirectory } from "./AgentDirectory"
import type { SectionProps, SettingsWriter } from "@banda/ui/settings"
import type { AccountsProps } from "@banda/ui/slots"
import type { WindowApi } from "@banda/ui/module"
import { AccountSetup } from "./AccountSetup"
import { useThisName } from "./Elsewhere"
import { EndingStrip, useSignIns } from "./SignInLine"
import { endingSoon, signInSaid } from "./signins"
import { SignInHere } from "./SignInHere"
import { AccountPage, Row, type Roles } from "./AccountPage"
import {
  groupsOf,
  limitsFor,
  limitNote,
  machineAccounts,
  pickStart,
  refusedOf,
  startSummary,
} from "./accounts"

/**
 * A settings file, as the settings Pane writes it (ADR 0016): through
 * `banda settings`, which keeps the Person's text and refuses what the
 * engine would not read. Each answers what was wrong, or nothing.
 */
export type SettingsFile = {
  /** Sets `key`, as `harness.codex.enabled`, to a TOML value. */
  set: (key: string, value: string) => Promise<string[]>
  /** Takes `key` out; in `harnesses.toml`, `harness.codex` takes the
   * whole entry out. */
  reset: (key: string) => Promise<string[]>
  /** Opens the file in the Person's editor; none for another machine's,
   * which this computer cannot open (ADR 0106, decision 7). */
  reveal?: () => void
}

export type Props = {
  engine: Engine
  others?: SectionProps["others"]
  /** The machine it shows, by name, when it is another than this
   * window's: a sign-in there shows only its ways that work from this
   * computer (ADR 0186, decision 1). */
  there?: string
  /** A Project, where there is one: what a new Thread starts with is
   * offered in it, and a sign-in in a terminal runs there. */
  project?: ProjectId
  open: Open
  harnesses: SettingsFile
  /** Writes the machine's settings files, for what fills an account's
   * page (`account.starts`). */
  writer: SettingsWriter
  run?: WindowApi["run"]
  uses?: AccountsProps["uses"]
}

/** The Harness a new entry is an account of, or none for a Harness of
 * its own. */
type Adding = { of?: { harness: string; name: string } }

/**
 * The settings Pane's Agents (ADR 0016, decision 7; ADR 0093, decision 9):
 * The selected machine’s defaults, then accounts by Agent across
 * machines (ADR 0203). A card opens the
 * account's page, and so does a link that names its entry. The Harnesses
 * and their accounts are the machine's module `harnesses` (ADR 0040), so
 * they show with no Project, as that machine says them and as it tells
 * they changed, by hand too (ADR 0108, decision 4). What a message written
 * while an Agent works does is `agents.toml`'s, drawn from its schema under
 * these.
 */
export function AgentsSettings({
  lit,
  ...props
}: Props & {
  /** A link's entry: its page opens. */
  lit?: string
}) {
  const { engine, uses } = props
  const live = useAccountList(engine)
  // A new link opens its entry's page.
  const [opened, setOpened] = useState({ lit, id: lit })
  if (opened.lit !== lit) setOpened({ lit, id: lit })
  const open = (id: string | undefined) => setOpened({ lit, id })
  const [adding, setAdding] = useState<Adding>()
  // The login elsewhere being signed in here: kept apart from its card,
  // which goes as the sign-in lands.
  const [signing, setSigning] = useState<{
    away: LoginElsewhere
    omarchy?: boolean
  }>()
  const here = useThisName(engine)
  const scoped = props.others?.length ? (props.there ?? here) : undefined
  const told = useAgentsTold(engine, true).count
  const { starts: last, waiting, refusal } = useStartsOn(engine, told)
  const starts = waiting || refusal ? undefined : last
  const { limits, answered, now } = useLimitsNow(engine)
  const signIns = useSignIns(engine)
  if (live.state === "loading") return <Spinner />
  if (live.state === "refused") return <Problem>{live.refusal.message}</Problem>
  const answer = live.view
  const list = answer.accounts
  const on = list.filter((one) => one.enabled)
  const roles: Roles = { default: answer.default, fallback: answer.fallback }
  const groups = groupsOf(answer)
  const shown = list.find((one) => one.id === opened.id)
  const of = (one: HarnessView) =>
    groups.find((group) => group.harness === one.harness)!.name
  const harnessOf = (id: string) =>
    answer.harnesses.find((one) => one.id === id)
  const limitsOf = (id: string) => {
    const reading = limitsFor(limits, id)
    return { limits: reading, limitNote: limitNote(reading, id) }
  }
  if (shown)
    return (
      <AccountPage
        // Another role is told another thing of the same Account.
        key={String(!answer.refused)}
        {...props}
        harness={shown}
        of={of(shown)}
        signsIn={shown.signs_in}
        {...limitsOf(shown.id)}
        now={now}
        use={uses?.get(shown.id)}
        roles={roles}
        refused={refusedOf(answer, shown.id)}
        setsUp={!answer.refused}
        onBack={() => open(undefined)}
      />
    )
  const nameOf = (id: string) => list.find((one) => one.id === id)?.name ?? id
  const signInOf = (id: string) => signIns.find((one) => one.account === id)
  return (
    <div className="flex flex-col gap-6">
      {(answer.default !== undefined || starts || refusal) && (
        <StartAccounts
          machine={scoped}
          starts={starts}
          refusal={refusal}
          limits={answered ? limits : undefined}
          on={on}
          chosen={roles}
          still={answer.refused?.why}
          engine={engine}
        />
      )}
      <EndingStrip
        ending={endingSoon(
          signIns,
          on.filter((one) => !refusedOf(answer, one.id)),
          now
        )}
        now={now}
        onRenew={open}
      />
      <Keyed
        around
        dataKey="harness"
        className="flex flex-col gap-2 rounded-control"
      >
        <AgentDirectory
          current={{
            key: "selected",
            name: props.there ?? here,
            remote: !!props.there,
            engine,
            show: open,
            answer,
          }}
          others={props.others}
          onAdd={(of) => setAdding({ of })}
          onSign={setSigning}
          details={(one) => ({
            ...limitsOf(one.id),
            now,
            use: uses?.get(one.id),
            machines: answer.machines?.find((m) => m.account === one.id),
            said: signInSaid(signInOf(one.id), nameOf, now),
          })}
        />
        {!answer.refused && (
          <Button
            variant="outline"
            className="h-auto min-h-8 justify-start border-dashed text-left whitespace-normal text-muted-foreground"
            onClick={() => setAdding({})}
          >
            <PlusIcon />
            Add an Agent that speaks ACP{scoped && " on " + scoped}
          </Button>
        )}
      </Keyed>
      {signing && (
        <SignInHere
          engine={engine}
          accounts={answer}
          away={signing.away}
          omarchy={signing.omarchy}
          on={here}
          there={props.there}
          onClose={() => setSigning(undefined)}
        />
      )}
      {adding?.of && harnessOf(adding.of.harness)?.profiles ? (
        <AccountSetup
          engine={engine}
          base={list.find((one) => one.harness === adding.of!.harness)!}
          answer={answer}
          there={props.there}
          onClose={() => setAdding(undefined)}
        />
      ) : (
        <AddEntry
          file={props.harnesses}
          taken={list}
          adding={adding}
          onClose={() => setAdding(undefined)}
        />
      )}
    </div>
  )
}

/** None: the select's value for no fallback. */
const NO_FALLBACK = "none"

/**
 * Where a new Thread starts (ADR 0093, decision 7): the default account,
 * and the fallback it starts on while the default is out, of any Harness,
 * as the machine names them.
 */
function StartAccounts({
  machine,
  starts,
  limits,
  refusal,
  on,
  chosen,
  still,
  engine,
}: {
  machine?: string
  limits: readonly Limits[] | undefined
  refusal?: string
  starts: StartsOn | undefined
  /** The entries that are on. */
  on: readonly HarnessView[]
  chosen: Roles
  /** Why its Person may not choose them, as the engine says. */
  still?: string
  engine: Engine
}) {
  const { refused, write } = useWrite()
  const choices = machineAccounts(on)
  const summary = starts && startSummary(starts, on, chosen, limits)
  const blocked = starts?.out && !starts.fallback
  return (
    <Card size="sm" role="group" aria-label="New Tasks">
      <CardHeader role="status" className="flex items-start gap-2">
        {blocked ? (
          <CircleAlertIcon className="mt-0.5 size-4 shrink-0 text-warning" />
        ) : starts?.fallback ? (
          <CircleCheckIcon className="mt-0.5 size-4 shrink-0 text-added" />
        ) : null}
        <div className="min-w-0 space-y-1 wrap-anywhere">
          <CardTitle>
            {summary?.title ?? "New Tasks"}
            {machine && ` · ${machine}`}
          </CardTitle>
          {(refusal || summary?.detail) && (
            <CardDescription className="text-meta">
              {refusal ?? summary?.detail}
            </CardDescription>
          )}
        </div>
      </CardHeader>
      {chosen.default !== undefined && (
        <CardContent className="-mb-(--card-spacing) flex flex-col divide-y border-t px-0">
          <Keyed dataKey="start.account">
            <Row inset title="Default" about="First choice for new Tasks.">
              <AccountSelect
                label="Default account"
                value={chosen.default}
                accounts={choices}
                onChange={
                  still
                    ? undefined
                    : (id) => write(pickStart(engine, "account", id))
                }
              />
            </Row>
          </Keyed>
          <Keyed dataKey="start.fallback">
            <Row
              inset
              title="Fallback"
              about="Used when the default can’t take new Tasks."
            >
              <AccountSelect
                label="Fallback account"
                value={chosen.fallback ?? NO_FALLBACK}
                accounts={choices.filter((one) => one.id !== chosen.default)}
                none="None"
                onChange={
                  still
                    ? undefined
                    : (id) =>
                        write(
                          pickStart(
                            engine,
                            "fallback",
                            id === NO_FALLBACK ? undefined : id
                          )
                        )
                }
              />
            </Row>
          </Keyed>
          <p className="px-3 py-2 text-meta text-muted-foreground">
            Running Tasks stay on their current account.{still && ` ${still}`}
          </p>
          {refused.length > 0 && (
            <div className="px-3 py-2">
              {refused.map((message) => (
                <Problem key={message}>{message}</Problem>
              ))}
            </div>
          )}
        </CardContent>
      )}
    </Card>
  )
}

/** A choice of one of `accounts`, each by its emblem and name; with
 * `none`, of none of them too. Without `onChange`, only what is chosen shows. */
function AccountSelect({
  label,
  value,
  accounts,
  none,
  onChange,
}: {
  label: string
  value: string
  accounts: readonly HarnessView[]
  none?: string
  onChange?: (id: string) => void
}) {
  const named = (id: string) => {
    const one = accounts.find((account) => account.id === id)
    return one ? <Emblem of={one} named /> : none
  }
  if (!onChange)
    return (
      <span
        role="group"
        aria-label={label}
        className="text-ui text-muted-foreground"
      >
        {named(value)}
      </span>
    )
  return (
    <Select value={value} onValueChange={(id) => onChange(id as string)}>
      <SelectTrigger aria-label={label} className="min-w-44">
        <SelectValue>{named}</SelectValue>
      </SelectTrigger>
      <SelectContent>
        {none && <SelectItem value={NO_FALLBACK}>{none}</SelectItem>}
        {accounts.map((one) => (
          <SelectItem key={one.id} value={one.id}>
            <Emblem of={one} named />
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/**
 * A new entry in `harnesses.toml`: any agent that speaks ACP, by its
 * command, or another account of a Harness, which takes its program. The
 * steps of Add account, its folder made and signed in, come later
 * (ADR 0093, decision 9).
 */
function AddEntry({
  file,
  taken,
  adding,
  onClose,
}: {
  file: SettingsFile
  taken: HarnessView[]
  adding: Adding | undefined
  onClose: () => void
}) {
  const of = adding?.of
  const [name, setName] = useState("")
  const [id, setId] = useState<string>()
  const [line, setLine] = useState("")
  const wanted = id ?? idOf(name)
  const [command, ...args] = wordsOf(line)
  const wrong = !/^[a-z0-9][a-z0-9-]*$/.test(wanted)
    ? "An ID is small letters, digits and dashes."
    : taken.some((h) => h.id === wanted)
      ? `There is an Agent with the ID ${wanted} already.`
      : undefined
  const ready =
    !wrong && (of !== undefined || command !== undefined) && name.trim() !== ""
  const close = () => {
    setName("")
    setId(undefined)
    setLine("")
    onClose()
  }
  const { refused, write } = useWrite({ onWritten: close })
  const add = () => {
    if (!ready) return
    const named = `name = ${tomlOf(name.trim())}`
    const entry = of
      ? `{ ${named}, of = ${tomlOf(of.harness)} }`
      : `{ ${named}, command = ${tomlOf(command!)}, args = ${tomlOf(args)} }`
    write(file.set(`harness.${wanted}`, entry))
  }
  const title = of
    ? `Add ${/^[aeiou]/i.test(of.name) ? "an" : "a"} ${of.name} account`
    : "Add an Agent"
  return (
    <Dialog
      open={adding !== undefined}
      onOpenChange={(open) => !open && close()}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>
            {of
              ? `A new entry in harnesses.toml that runs ${of.name}. To sign in to another account, give it a config folder of its own in its environment there (CLAUDE_CONFIG_DIR or CODEX_HOME).`
              : "A new entry in harnesses.toml: an agent's program that speaks ACP."}
          </DialogDescription>
        </DialogHeader>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            add()
          }}
        >
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="harness-name">Name</FieldLabel>
              <Input
                id="harness-name"
                value={name}
                placeholder={of ? "Work" : "My Agent"}
                onChange={(event) => setName(event.target.value)}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor="harness-id">ID</FieldLabel>
              <Input
                id="harness-id"
                value={wanted}
                onChange={(event) => setId(event.target.value)}
                className="font-mono"
              />
              <FieldDescription>
                How Tasks name it. It stays: a Task keeps the ID.
              </FieldDescription>
            </Field>
            {!of && (
              <Field>
                <FieldLabel htmlFor="harness-command">Command</FieldLabel>
                <Input
                  id="harness-command"
                  value={line}
                  placeholder="my-agent --stdio"
                  onChange={(event) => setLine(event.target.value)}
                  className="font-mono"
                />
                <FieldDescription>
                  The program that speaks ACP on its stdio, then its arguments.
                </FieldDescription>
              </Field>
            )}
            {name && wrong && <Problem>{wrong}</Problem>}
            {refused.map((message) => (
              <Problem key={message}>{message}</Problem>
            ))}
          </FieldGroup>
          <DialogFooter className="mt-4">
            <DialogClose render={<Button variant="outline" />}>
              Cancel
            </DialogClose>
            <Button type="submit" disabled={!ready}>
              Add
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** `Gemini CLI` as `gemini-cli`. */
function idOf(name: string): string {
  return name
    .toLowerCase()
    .replaceAll(/[^a-z0-9]+/g, "-")
    .replaceAll(/^-|-$/g, "")
}
