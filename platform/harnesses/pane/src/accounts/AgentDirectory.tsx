/** One Agent, its machines below it (ADR 0203). An account ID only
 * means something together with the machine that supplied it. */
import { useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type {
  AccountList,
  HarnessView,
  LoginElsewhere,
} from "@banda/contract/harnesses"
import type { SectionProps } from "@banda/ui/settings"
import { Button } from "@banda/ui/components/button"
import { Emblem } from "@banda/ui/components/emblem"
import { elsewhereKey, useAccountLists } from "@banda/ui/hooks/use-harnesses"
import { useWrite } from "@banda/ui/hooks/use-write"
import {
  ChevronRightIcon,
  LaptopIcon,
  ServerIcon,
  PlusIcon,
} from "lucide-react"
import { AccountCard, type CardProps } from "./AccountCards"
import { AccountRole } from "./AccountPage"
import { AccountSetup } from "./AccountSetup"
import { ElsewhereCard } from "./Elsewhere"
import { addBuiltIn, byAgent, limitPreview, refusedOf } from "./accounts"

type Target = {
  key: string
  name: string
  remote: boolean
  engine: Engine
  answer: AccountList
  show: (id: string) => void
}
type Actions = {
  onAdd: (of: { harness: string; name: string }) => void
  onSign: (login: { away: LoginElsewhere; omarchy?: boolean }) => void
  details: (
    one: HarnessView
  ) => Pick<
    CardProps,
    "now" | "use" | "limits" | "limitNote" | "machines" | "said"
  >
}

type Group = ReturnType<typeof byAgent<Target>>[number][1][number]

const NO_OTHERS: NonNullable<SectionProps["others"]> = []
export function AgentDirectory({
  current,
  others = NO_OTHERS,
  ...actions
}: Actions & { current: Target; others?: SectionProps["others"] }) {
  const online = useMemo(() => others.filter((one) => !one.away), [others])
  const engines = useMemo(() => online.map((one) => one.engine), [online])
  const lists = useAccountLists(engines)
  const machines = [
    current,
    ...online.flatMap((other, i) => {
      const read = lists[i]
      return read?.state !== "ready" ? [] : [{ ...other, answer: read.view }]
    }),
  ]
  return (
    <div className="flex flex-col gap-2">
      {others.map((other) => {
        const read = lists[online.indexOf(other)]
        const why = other.away
          ? "Offline"
          : read?.state === "refused"
            ? read.refusal.message
            : read?.state === "loading"
              ? "Checking…"
              : undefined
        return (
          why && (
            <p key={other.key} className="text-meta text-muted-foreground">
              {other.name} · {why}
            </p>
          )
        )
      })}
      <div className="divide-y overflow-hidden rounded-card bg-foreground/5">
        {byAgent(machines).map(([id, groups]) => (
          <Agent
            key={id}
            groups={groups}
            current={current}
            several={others.length > 0}
            actions={actions}
          />
        ))}
      </div>
    </div>
  )
}

function Agent({
  groups,
  current,
  several,
  actions,
}: {
  groups: Group[]
  current: Target
  several: boolean
  actions: Actions
}) {
  const first = groups[0]!
  const { entry, name } = first
  // Keep the offer to sign in here visible when a login exists elsewhere.
  const [open, setOpen] = useState(
    () =>
      (!several && !first.available) ||
      [current.answer.elsewhere, current.answer.omarchy].some((offers) =>
        offers?.some((offer) => offer.harness === entry.harness)
      )
  )
  const configured = groups.filter((one) => !one.available)
  // An id on a different machine is a different account. Only a
  // single enabled entry on the selected machine has an unambiguous role.
  const selected = configured.find((group) => group.target === current)
  const single =
    !open && selected?.accounts.length === 1 ? selected.accounts[0] : undefined
  const preview = single?.enabled ? actions.details(single) : undefined
  const summary =
    preview?.limitNote ??
    (preview?.limits && limitPreview(preview.limits, preview.now))
  const subtitle = [
    several ? configured.map((one) => one.target.name).join(", ") : "",
    !configured.length
      ? "Available to add"
      : configured.every((one) =>
            one.accounts.every((account) => !account.enabled)
          )
        ? "Off for new Tasks"
        : "",
  ]
    .filter(Boolean)
    .join(" · ")
  return (
    <section aria-label={name + " accounts"}>
      <button
        type="button"
        className="flex w-full items-center gap-3 px-3 py-3 text-left outline-none hover:bg-accent/60 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Emblem of={entry} className="size-6" />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="text-ui font-medium">{name}</span>
          {subtitle && (
            <span className="truncate text-meta text-muted-foreground">
              {subtitle}
            </span>
          )}
        </span>
        {single?.enabled && (
          <AccountRole roles={current.answer} id={single.id} />
        )}
        {summary && (
          <span
            title={summary}
            className="max-w-1/3 truncate text-meta text-muted-foreground"
          >
            {summary}
          </span>
        )}
        <ChevronRightIcon className={open ? "size-4 rotate-90" : "size-4"} />
      </button>
      {open && (
        <div className="divide-y border-t">
          {groups.map((group) => (
            <Machine
              key={
                group.target === current
                  ? "current"
                  : "other:" + group.target.key
              }
              group={group}
              several={several}
              actions={group.target === current ? actions : undefined}
            />
          ))}
        </div>
      )}
    </section>
  )
}

function Machine({
  group,
  several,
  actions,
}: {
  group: Group
  several: boolean
  actions?: Actions
}) {
  const { target, accounts, entry, harness, available, name } = group
  const { engine, answer, remote } = target
  const [adding, setAdding] = useState(false)
  const { write, refused } = useWrite()
  const info = answer.harnesses.find((one) => one.id === harness)
  const Icon = remote ? ServerIcon : LaptopIcon
  const label = several ? target.name : undefined
  // One with no profiles is written in the machine's file, an admin's. An
  // engine from before `adds` refuses a viewer at the last press.
  const canAdd = info?.profiles
    ? answer.refused?.adds !== false
    : !info?.signs_in && actions && !answer.refused
  return (
    <div className="flex flex-col gap-1 py-2">
      {(label || available || canAdd) && (
        <div className="flex items-center justify-between gap-2 px-3">
          <span className="flex min-w-0 items-center gap-2 text-meta text-muted-foreground">
            {label && <Icon className="size-4" />}
            <span className="truncate">
              {label ?? (available ? "Not in Banda" : "Accounts")}
            </span>
          </span>
          {available ? (
            <Button
              size="xs"
              variant="outline"
              onClick={() => write(addBuiltIn(engine, entry.id))}
            >
              Add {name}
            </Button>
          ) : (
            canAdd && (
              <Button
                size="xs"
                variant="ghost"
                className="-mr-2"
                aria-label={
                  "Add " +
                  (/^[aeiou]/i.test(name) ? "an " : "a ") +
                  name +
                  " account"
                }
                onClick={() =>
                  actions ? actions.onAdd({ harness, name }) : setAdding(true)
                }
              >
                <PlusIcon />
                Add account
              </Button>
            )
          )}
        </div>
      )}
      {refused.map((message) => (
        <p key={message} className="px-3 text-meta text-destructive">
          {message}
        </p>
      ))}
      {accounts.map((one) => (
        <AccountCard
          // Another role is told another thing of the same Account.
          key={`${one.id} ${!answer.refused} ${!refusedOf(answer, one.id)}`}
          engine={engine}
          machine={label}
          remote={remote}
          single={accounts.length === 1 && one.name === name}
          harness={one}
          roles={{ default: answer.default, fallback: answer.fallback }}
          refused={refusedOf(answer, one.id)}
          setsUp={!answer.refused}
          {...(actions?.details(one) ?? { now: 0 })}
          onOpen={() => target.show(one.id)}
        />
      ))}
      {actions &&
        [
          ...(answer.elsewhere ?? []).map((away) => ({ away, omarchy: false })),
          ...(answer.omarchy ?? []).map((away) => ({ away, omarchy: true })),
        ]
          .filter(({ away }) => away.harness === harness)
          .map(({ away, omarchy }) => (
            <ElsewhereCard
              key={String(omarchy) + elsewhereKey(away)}
              away={away}
              here={target.name}
              {...(omarchy && {
                line: "Found in Omarchy",
                action: "Sign in to Banda",
              })}
              onSign={() => actions.onSign({ away, omarchy })}
            />
          ))}
      {answer.setup_notes?.[harness] && (
        <p className="px-3 py-1 text-meta text-muted-foreground">
          {answer.setup_notes[harness]}
        </p>
      )}
      {adding && (
        <AccountSetup
          engine={engine}
          base={entry}
          answer={answer}
          there={remote ? target.name : undefined}
          onClose={() => setAdding(false)}
        />
      )}
    </div>
  )
}
