/**
 * An account's page in Settings → Agents (ADR 0093, decision 9): its
 * emblem large on its colour, its name to edit in place, whether new
 * Threads start on it, what its Harness says of it, its limits, what
 * Banda knows of it, its emblem's picker, and how its entry starts.
 */
import { type ReactNode, useEffect, useRef, useState } from "react"
import type { Engine } from "@banda/contract"
import type {
  Account,
  HarnessView,
  Icon,
  Limits,
  UpdateAccount,
} from "@banda/contract/harnesses"
import { tomlOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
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
  COLOUR_NAMES,
  Emblem,
  ICON_NAMES,
  emblemColour,
  iconGroupsOf,
} from "@banda/ui/components/emblem"
import { Input } from "@banda/ui/components/input"
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemTitle,
} from "@banda/ui/components/item"
import { Spinner } from "@banda/ui/components/spinner"
import { Switch } from "@banda/ui/components/switch"
import { useAct } from "@banda/ui/hooks/use-act"
import { useWrite } from "@banda/ui/hooks/use-write"
import { useSlot } from "@banda/ui/slots"
import { cn } from "@banda/ui/lib/utils"
import { problem } from "@banda/ui/lib/words"
import { clock } from "@banda/core/react"
import {
  ArrowLeftIcon,
  CheckIcon,
  FileCogIcon,
  LogOutIcon,
  RotateCwIcon,
  Trash2Icon,
} from "lucide-react"
import { useAccount, useHarnesses } from "@banda/ui/hooks/use-harnesses"
import { percent } from "../limits"
import { AccountLogin } from "./AccountLogin"
import { commandLine, wordsOf } from "./sign-in"
import { Problem, Ways, Warning } from "./SignIn"
import { outOf } from "@banda/ui/hooks/use-starts-on"
import type { AccountUsed } from "@banda/ui/slots"
import type { Props } from "./AgentsSettings"
import {
  KIND_WORDS,
  measured,
  lastWords,
  pickStart,
  threadsWords,
  startFailed,
} from "./accounts"

/** Which account new Threads start on, and which while it is out. */
export type Roles = { default?: string; fallback?: string }

type PageProps = Props & {
  harness: HarnessView
  /** Its Harness's name, as its group shows it. */
  of: string
  /** Whether Banda manages sign-in for accounts of this Harness. */
  signsIn?: boolean
  limits?: Limits
  limitNote?: string
  now: number
  use?: AccountUsed
  roles: Roles
  /** Why its Person may not change it, as the engine says. */
  refused?: string
  /** Whether its Person may change what the machine starts it with. */
  setsUp: boolean
}

/** An account's page. */
export function AccountPage({
  onBack,
  ...props
}: PageProps & { onBack: () => void }) {
  const { engine, harness, harnesses, roles, project, setsUp } = props
  const { refused, write } = useWrite({ against: harness })
  const starts = useSlot("account.starts")
  const update = (change: Omit<UpdateAccount, "harness">) =>
    write(
      engine
        .command("harnesses.update_account", {
          harness: harness.id,
          ...change,
        })
        .then(() => [])
    )
  // The page opens at its top, wherever the cards were scrolled.
  const top = useRef<HTMLDivElement>(null)
  useEffect(() => {
    top.current?.scrollIntoView({ block: "start" })
  }, [harness.id])
  return (
    <div
      ref={top}
      role="group"
      aria-label={harness.name}
      className="flex flex-col gap-4"
    >
      <Button variant="ghost" size="sm" className="self-start" onClick={onBack}>
        <ArrowLeftIcon />
        Accounts
      </Button>
      <Hero
        harness={harness}
        of={props.of}
        onName={props.refused ? undefined : (name) => update({ name })}
        toggle={
          props.refused ? (
            <AccountRole roles={roles} id={harness.id} />
          ) : (
            <Switch
              label={`${harness.name} on`}
              on={harness.enabled}
              onChange={(enabled) => update({ enabled })}
            />
          )
        }
      />
      {props.refused && (
        <p className="text-ui text-muted-foreground">{props.refused}</p>
      )}
      {refused.map((message) => (
        <Problem key={message}>{message}</Problem>
      ))}
      {harness.enabled ? (
        !props.refused && (
          <>
            {!harness.person && (
              <RoleButtons harness={harness} roles={roles} engine={engine} />
            )}
            <Reading {...props} />
          </>
        )
      ) : (
        <p className="text-ui text-muted-foreground">
          Off: no new Task starts on it.
        </p>
      )}
      <Section title="Limits">
        {props.limitNote && (
          <p className="text-ui text-muted-foreground">{props.limitNote}</p>
        )}
        {props.limits && props.limits.windows.length > 0 && (
          <LimitRows limits={props.limits} now={props.now} />
        )}
      </Section>
      <Section title="In Banda">
        <Facts
          rows={[
            ["Tasks", threadsWords(props.use?.threads ?? 0)],
            ["Last used", lastWords(props.use?.last, props.now)],
            ["This week", `${props.use?.turns ?? 0} Turns`],
          ]}
        />
      </Section>
      {!props.refused && (
        <Section title="Emblem">
          <EmblemPicker
            harness={harness}
            onIcon={(icon) => update({ icon })}
            onColour={(colour) => update({ colour })}
          />
        </Section>
      )}
      {harness.enabled && project && setsUp && starts.length > 0 && (
        <Section title="New Tasks on it">
          {starts.map(({ id, Fill }) => (
            <Fill
              key={id}
              engine={engine}
              project={project}
              harness={harness}
              of={props.of}
              write={write}
              writer={props.writer}
              run={props.run}
            />
          ))}
        </Section>
      )}
      {!props.refused && (
        <Row
          title="Remove"
          about="Moves its Tasks to the default after their current Turn. Keeps its profile signed in."
        >
          <Remove
            engine={props.engine}
            harness={harness}
            roles={roles}
            count={props.use?.threads}
            onRemoved={onBack}
          />
        </Row>
      )}
      <Section title="How it starts">
        <HowItStarts
          harness={harness}
          file={harnesses}
          write={write}
          setsUp={setsUp}
        />
      </Section>
    </div>
  )
}

/** The emblem large on its colour, the name, to edit in place with
 * `onName`, and its Harness and kind. */
function Hero({
  harness,
  of,
  onName,
  toggle,
}: {
  harness: HarnessView
  of: string
  onName?: (name: string) => void
  toggle: ReactNode
}) {
  const commit = (text: string) => {
    const name = text.trim()
    if (name && name !== harness.name) onName?.(name)
  }
  return (
    <div
      className="flex items-center gap-3 rounded-card p-4"
      style={{
        background: `color-mix(in srgb, ${emblemColour(harness)} 14%, transparent)`,
      }}
    >
      <Emblem of={harness} className="size-10" />
      <div className="min-w-0 flex-1">
        {onName ? (
          <Input
            // A new name from the file starts the field afresh.
            key={harness.name}
            aria-label="Account name"
            defaultValue={harness.name}
            className="-ml-2 h-8 border-transparent bg-transparent px-2 text-ui font-medium shadow-none hover:border-input focus-visible:bg-background dark:bg-transparent"
            onBlur={(event) => commit(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") commit(event.currentTarget.value)
            }}
          />
        ) : (
          <p className="truncate text-ui font-medium">{harness.name}</p>
        )}
        <p className="text-meta text-muted-foreground">
          {of} · {KIND_WORDS[harness.kind]}
        </p>
      </div>
      {toggle}
    </div>
  )
}

/** Whether new Tasks start on the Account `id`, or fall back to it. */
export function AccountRole({ roles, id }: { roles: Roles; id: string }) {
  const role =
    roles.default === id
      ? "Default"
      : roles.fallback === id
        ? "Fallback"
        : undefined
  return role ? (
    <span
      className={cn(
        "rounded-control bg-foreground/8 px-1.5 py-0.5 text-meta",
        role === "Fallback" && "text-muted-foreground"
      )}
    >
      {role}
    </span>
  ) : null
}

/** "Make default" and "Use as fallback", as New Threads chooses them. */
function RoleButtons({
  harness,
  roles,
  engine,
}: {
  harness: HarnessView
  roles: Roles
  engine: Engine
}) {
  const { refused, write } = useWrite()
  const isDefault = roles.default === harness.id
  const isFallback = roles.fallback === harness.id
  return (
    <div className="flex flex-col gap-2">
      <div className="grid grid-cols-2 gap-2">
        <Button
          variant="outline"
          size="sm"
          aria-pressed={isDefault}
          className={cn(isDefault && "border-ring")}
          disabled={isDefault}
          onClick={() => write(pickStart(engine, "account", harness.id))}
        >
          {isDefault && <CheckIcon />}
          {isDefault ? "Default" : "Make default"}
        </Button>
        <Button
          variant="outline"
          size="sm"
          aria-pressed={isFallback}
          className={cn(isFallback && "border-ring")}
          disabled={isDefault}
          title={isDefault ? "The default is not its own fallback." : undefined}
          onClick={() =>
            write(
              pickStart(engine, "fallback", isFallback ? undefined : harness.id)
            )
          }
        >
          {isFallback && <CheckIcon />}
          {isFallback ? "Fallback" : "Use as fallback"}
        </Button>
      </div>
      {refused.map((message) => (
        <Problem key={message}>{message}</Problem>
      ))}
    </div>
  )
}

/** What a Harness runs: the Person's CLI with its version, through its
 * adapter. */
function runs({ cli, adapter }: Account): string {
  const own = cli && [cli.path.split("/").pop(), cli.version].filter(Boolean)
  const through = adapter && `${adapter.name} ${adapter.version}`
  return [own?.join(" "), through].filter(Boolean).join(" · ")
}

/** Asks the Harness, which starts it if it does not run; again at a
 * Person's "check again", and as its account changes. */
function Reading(props: PageProps) {
  const { engine, harness } = props
  const [checks, setChecks] = useState(0)
  const read = useAccount(engine, harness.id, checks)
  const account = read.state === "ready" ? read.view.account : undefined
  const failed = startFailed(read)
  return (
    <Section
      title="Signed in"
      action={
        read.state !== "loading" && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Check ${harness.name} again`}
            title="Check again"
            onClick={() => setChecks((n) => n + 1)}
          >
            <RotateCwIcon />
          </Button>
        )
      }
    >
      {read.state === "loading" && (
        <span className="flex items-center gap-2 text-ui text-muted-foreground">
          <Spinner /> Starting {harness.name}…
        </span>
      )}
      {failed && (
        <Problem>
          {harness.name} does not start: {failed.message}
        </Problem>
      )}
      {read.state === "refused" && !failed && (
        <p className="text-ui text-muted-foreground">{read.refusal.message}</p>
      )}
      {account?.cli?.outdated && <Warning>{account.cli.outdated}</Warning>}
      {account && <AccountState {...props} account={account} />}
      {account && <Facts rows={[["Runs", runs(account), account.cli?.path]]} />}
    </Section>
  )
}

/** Who is signed in, as the Harness says, and signing in or out. The
 * email shows here and on the card, never in a Thread (decision 6). */
function AccountState({
  engine,
  there,
  project,
  harness,
  of,
  signsIn,
  open,
  limits,
  account,
}: PageProps & { account: Account }) {
  const who = account.signed_in_as
  if (who?.signed_in)
    return (
      <div className="flex flex-col items-start gap-2">
        <Facts
          rows={[
            ["Plan", limits?.plan ?? who.label],
            [
              "Email",
              who.email_of_another
                ? `Unknown. ${of} reports an email for a different account.`
                : (who.email ?? limits?.email),
            ],
            ["Organization", who.organization],
            ["Sign-in", who.detail ? `Holds (${who.detail})` : "Holds"],
          ]}
        />
        {account.signs_out && <SignOut engine={engine} harness={harness} />}
      </div>
    )
  return (
    <div className="flex flex-col gap-2">
      <p className="text-ui text-muted-foreground">
        {who
          ? "Not signed in."
          : `${harness.name} does not say who is signed in.`}
      </p>
      {signsIn ? (
        <AccountLogin engine={engine} harness={harness.id} on={there} />
      ) : (
        <Ways
          engine={engine}
          project={project}
          harness={harness.id}
          ways={account.ways}
          open={open}
        />
      )}
    </div>
  )
}

/** Each of its limit windows, how much of it is spent and when it starts
 * again. */
function LimitRows({ limits, now }: { limits: Limits; now: number }) {
  const out = outOf(limits, now)
  return (
    <div className="flex flex-col gap-2">
      {limits.windows.map((window) => {
        const used = measured(window, now)
        return (
          <div
            key={window.id}
            className="grid grid-cols-[7rem_1fr_auto] items-center gap-3 text-ui"
          >
            <span className="truncate">{window.label}</span>
            {used === undefined ? (
              <span className="text-meta text-muted-foreground">
                Awaiting update
              </span>
            ) : (
              <Meter label={window.label} used={used} />
            )}
            <span className="text-meta text-muted-foreground tabular-nums">
              {used !== undefined && percent(used)}
              {used !== undefined &&
                window.resets_at !== undefined &&
                ` · ${clock(window.resets_at, now)}`}
            </span>
          </div>
        )
      })}
      {out && (
        <p className="text-meta text-destructive">
          Out{out.until === undefined ? "" : ` until ${clock(out.until, now)}`}.
        </p>
      )}
    </div>
  )
}

/** A limit window's bar: grey, amber from 80%, red when spent. */
export function Meter({ label, used }: { label: string; used: number }) {
  return (
    <div
      className="h-1 overflow-hidden rounded-full bg-foreground/10"
      role="meter"
      aria-label={`${label} used`}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(used)}
    >
      <div
        className={cn(
          "h-full rounded-full",
          used >= 100
            ? "bg-destructive"
            : used >= 80
              ? "bg-warning"
              : "bg-muted-foreground/70"
        )}
        style={{ width: `${used}%` }}
      />
    </div>
  )
}

/** The icons the account may take, by their groups, and the colours. */
export function EmblemPicker({
  harness,
  onIcon,
  onColour,
}: {
  harness: HarnessView
  onIcon: (icon: Icon) => void
  onColour: (colour: number) => void
}) {
  return (
    <div className="flex flex-col gap-2">
      {iconGroupsOf(harness.harness).map(({ group, icons }) => (
        <div key={group} role="group" aria-label={group}>
          <p className="mb-1 text-meta text-muted-foreground">{group}</p>
          <div className="flex flex-wrap gap-1">
            {icons.map((icon) => (
              <Button
                key={icon}
                variant="ghost"
                size="icon-sm"
                aria-label={ICON_NAMES[icon]}
                title={ICON_NAMES[icon]}
                aria-pressed={harness.icon === icon}
                className={cn(harness.icon === icon && "ring-2 ring-ring")}
                onClick={() => onIcon(icon)}
              >
                <Emblem of={{ ...harness, icon }} className="size-5" />
              </Button>
            ))}
          </div>
        </div>
      ))}
      <div role="group" aria-label="Colour" className="flex gap-2 pt-1">
        {COLOUR_NAMES.map((name, colour) => (
          <button
            key={name}
            type="button"
            aria-label={name}
            title={name}
            aria-pressed={harness.colour === colour}
            className={cn(
              "size-5 rounded-full ring-offset-2 ring-offset-background outline-none focus-visible:ring-2 focus-visible:ring-ring",
              harness.colour === colour && "ring-2 ring-ring"
            )}
            style={{ background: emblemColour({ ...harness, colour }) }}
            onClick={() => onColour(colour)}
          />
        ))}
      </div>
    </div>
  )
}

/** A part of the page, under a small heading. */
function Section({
  title,
  action,
  children,
}: {
  title: string
  action?: ReactNode
  children: ReactNode
}) {
  return (
    <section aria-label={title} className="flex flex-col gap-2">
      <h3 className="flex h-6 items-center justify-between text-meta font-medium text-muted-foreground uppercase">
        {title}
        {action}
      </h3>
      {children}
    </section>
  )
}

/** Names and their values, one a row; a row with no value is left out.
 * A third value is the value's tooltip. */
function Facts({ rows }: { rows: [string, string | undefined, string?][] }) {
  return (
    <dl className="grid grid-cols-[7rem_1fr] gap-x-3 gap-y-1 text-ui">
      {rows
        .filter(([, value]) => value)
        .map(([name, value, title]) => (
          <div key={name} className="contents">
            <dt className="text-muted-foreground">{name}</dt>
            <dd
              // Cut only where the title says the whole.
              className={cn("min-w-0", title ? "truncate" : "break-words")}
              title={title}
            >
              {value}
            </dd>
          </div>
        ))}
    </dl>
  )
}

/** How the entry starts its program, as the file says, to change here;
 * its environment's values may be secrets, so they stay in the file. */
function HowItStarts({
  harness,
  file,
  write,
  setsUp,
}: {
  harness: HarnessView
  file: Props["harnesses"]
  write: (said: Promise<string[]>) => void
  /** Without it only to read: it is the machine's to change. */
  setsUp: boolean
}) {
  const [program = "", ...args] = harness.command
  const line = commandLine({ program, args, env: {} })
  const commit = (text: string) => {
    const [command, ...rest] = wordsOf(text)
    if (!command || text === line) return
    const entry = `{ command = ${tomlOf(command)}, args = ${tomlOf(rest)} }`
    write(file.set(`harness.${harness.id}`, entry))
  }
  return (
    <div className="flex flex-col divide-y">
      <Row
        title="Command"
        about="The program that speaks ACP, then its arguments."
      >
        {setsUp ? (
          <Input
            // A new value from the file starts the field afresh.
            key={line}
            aria-label={`${harness.name} command`}
            defaultValue={line}
            className="h-8 w-72 max-w-full font-mono text-meta"
            onBlur={(event) => commit(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") commit(event.currentTarget.value)
            }}
          />
        ) : (
          <code className="max-w-72 truncate text-meta" title={line}>
            {line}
          </code>
        )}
      </Row>
      <Row
        title="Environment"
        about={
          harness.env.length === 0
            ? "None over yours."
            : `${harness.env.join(", ")}: their values stay in the file.`
        }
      >
        {file.reveal && setsUp && (
          <Button variant="outline" size="sm" onClick={file.reveal}>
            <FileCogIcon />
            Edit in harnesses.toml
          </Button>
        )}
      </Row>
    </div>
  )
}

/** A setting: its name and what it does, then its control. */
export function Row({
  inset,
  title,
  about,
  children,
}: {
  /** It stands in a card, whose edges its line reaches. */
  inset?: boolean
  title: string
  about: string
  children: ReactNode
}) {
  return (
    <Item className={cn("rounded-none", inset ? "border-0 px-3 py-3" : "px-0")}>
      <ItemContent className="min-w-40">
        <ItemTitle>{title}</ItemTitle>
        <ItemDescription className="text-meta">{about}</ItemDescription>
      </ItemContent>
      <ItemActions>{children}</ItemActions>
    </Item>
  )
}

function Remove({
  engine,
  harness,
  roles,
  count,
  onRemoved,
}: {
  engine: Engine
  harness: HarnessView
  roles: Roles
  count?: number
  onRemoved: () => void
}) {
  const [asking, setAsking] = useState(false)
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<string>()
  // The default its machine names is on, so its Threads can go there.
  const target = useHarnesses(engine).find((h) => h.id === roles.default)
  const canRemove = target !== undefined && target.id !== harness.id
  const remove = async () => {
    setBusy(true)
    setRefused(undefined)
    try {
      await engine.command("harnesses.remove_account", {
        harness: harness.id,
        to: target?.id,
      })
      onRemoved()
    } catch (error) {
      setRefused(problem(error))
    } finally {
      setBusy(false)
    }
  }
  return (
    <>
      <Button variant="ghost" size="sm" onClick={() => setAsking(true)}>
        <Trash2Icon />
        Remove
      </Button>
      <Dialog
        open={asking}
        onOpenChange={(open) => {
          if (!busy) setAsking(open)
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Remove {harness.name}?</DialogTitle>
            <DialogDescription>
              {canRemove
                ? `${count === undefined ? "Its Tasks move" : count === 1 ? "1 Task moves" : `${count} Tasks move`} to ${target.name} after their current Turn. History stays. Its profile stays signed in and is kept for existing sessions.`
                : "Choose another enabled default Account before removing this one."}
            </DialogDescription>
          </DialogHeader>
          {refused && <Problem>{refused}</Problem>}
          <DialogFooter>
            <DialogClose render={<Button variant="outline" disabled={busy} />}>
              Cancel
            </DialogClose>
            <Button
              variant="destructive"
              disabled={!canRemove || busy}
              onClick={() => void remove()}
            >
              {busy && <Spinner />}Remove account
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}

function SignOut({
  engine,
  harness,
}: {
  engine: Engine
  harness: HarnessView
}) {
  const [asking, setAsking] = useState(false)
  const signing = useAct()
  const signOut = async () => {
    const done = await signing.act(() =>
      engine.command("harnesses.sign_out", { harness: harness.id })
    )
    if (done !== undefined) setAsking(false)
  }
  return (
    <>
      <Button variant="outline" size="xs" onClick={() => setAsking(true)}>
        <LogOutIcon data-icon="inline-start" />
        Sign out
      </Button>
      <Dialog open={asking} onOpenChange={setAsking}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Sign out of {harness.name}?</DialogTitle>
            <DialogDescription>
              This signs {harness.name} out on this computer, in your own
              terminal too. Its Agents in every Project stop until someone signs
              in again; their Tasks stay.
            </DialogDescription>
          </DialogHeader>
          {signing.problem && <Problem>{signing.problem}</Problem>}
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>
              Cancel
            </DialogClose>
            <Button
              variant="destructive"
              disabled={signing.busy}
              onClick={() => void signOut()}
            >
              {signing.busy && <Spinner />}
              Sign out
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
