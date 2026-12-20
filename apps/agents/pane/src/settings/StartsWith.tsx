/**
 * What a new Task on an account starts with, on the account's page in
 * Settings, which the harnesses module draws: the agents App fills its
 * place `account.starts` (P5-4, #4702).
 */
import { type ReactNode, useCallback, useState } from "react"
import type { Defaults, OptionValue, Settings } from "@banda/contract/agents"
import { tomlOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemTitle,
} from "@banda/ui/components/item"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import { useRead } from "@banda/ui/hooks/use-read"
import { useFence } from "@banda/ui/hooks/use-status"
import type { AccountStartsProps, Filler } from "@banda/ui/slots"
import { Undo2Icon } from "lucide-react"
import { AllModels, HowPicker } from "../composer/HowPicker"
import { useHow } from "../composer/choice"
import { FENCE_LINK } from "./fence"
import { ModeMenu } from "./ThreadSettings"

/** What a new Thread on the Harness starts with, `agents.toml`'s
 * `[start.<id>]`: the Message box's own mode and "how", over what the
 * Harness offered in this Project, or last on this machine. */
function NewThreads({
  engine,
  project,
  harness,
  of,
  write,
  writer,
  run,
}: AccountStartsProps) {
  // Settings → General at the Fence row, which says why a new Thread does
  // not start in Full access (ADR 0083).
  const onFence = () => run?.("settings.open", { link: FENCE_LINK })
  // Asked again after its own writes, and as the window comes to the
  // front, for the Person's own edits.
  const [writes, setWrites] = useState(0)
  const front = useInFront()
  const read = useRead(
    useCallback(
      () =>
        engine.call("agents.defaults", { harness: harness.id }, { project }),
      // eslint-disable-next-line react-hooks/exhaustive-deps -- asked again on purpose
      [engine, project, harness.id, writes, front]
    )
  )
  const fence = useFence(engine)
  // What it was shows while it is asked again.
  const [shown, setShown] = useState<Defaults>()
  if (read.state === "ready" && read.value !== shown) setShown(read.value)
  const { settings, offer } = shown ?? {}
  const start = `start.${harness.id}`
  const change = (said: Promise<string[]>) =>
    write(said.finally(() => setWrites((n) => n + 1)))
  const onChange = (next: Settings) => {
    const changed = settings ? changesOf(settings, next) : []
    // One after another, as each rewrites the file.
    if (changed.length > 0)
      change(
        changed.reduce(
          (before: Promise<string[]>, [key, value]) =>
            before.then(() =>
              writer.set("agents.toml", `${start}.${key}`, tomlOf(value))
            ),
          Promise.resolve([])
        )
      )
  }
  // The same "how" and mode as a Task's Message box (ADR 0114).
  const { picked, how, howActs, allModels, closeAllModels } = useHow({
    engine,
    kind: harness.harness,
    name: of,
    settings,
    offer,
    configure: onChange,
  })
  if (!settings) return null
  return (
    <Row
      title="Starts with"
      about={`What a new Task on it starts with.${offer?.options.length ? "" : ` Its models show once a Task has run on ${of}.`}`}
    >
      <ModeMenu
        settings={settings}
        offer={{ options: picked.rest, plans: offer?.plans }}
        named
        disabled={false}
        onChange={onChange}
        fence={{ fence, onLearn: onFence }}
      />
      {how && howActs && <HowPicker how={how} disabled={false} {...howActs} />}
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={`${harness.name}'s own`}
        title="The Agent's own"
        onClick={() => change(writer.reset("agents.toml", start))}
      >
        <Undo2Icon />
      </Button>
      {allModels && how && howActs && (
        <AllModels
          how={how}
          title={of}
          onModel={howActs.onModel}
          onStar={howActs.onStar}
          onClose={closeAllModels}
        />
      )}
    </Row>
  )
}

/** The keys `next` changed from `settings`, and their values: one a
 * pick, both model and effort as "how" goes back to its defaults. */
function changesOf(
  settings: Settings,
  next: Settings
): [string, OptionValue][] {
  return [
    ...(next.mode !== settings.mode
      ? [["mode", next.mode] as [string, OptionValue]]
      : []),
    ...(next.plan !== settings.plan
      ? [["plan", next.plan] as [string, OptionValue]]
      : []),
    ...Object.entries(next.options).filter(
      ([id, value]) => settings.options[id] !== value
    ),
  ]
}

/** A setting: its name and what it does, then its control, as the
 * account's page draws its own. */
function Row({
  title,
  about,
  children,
}: {
  title: string
  about: string
  children: ReactNode
}) {
  return (
    <Item className="rounded-none px-0">
      <ItemContent className="min-w-40">
        <ItemTitle>{title}</ItemTitle>
        <ItemDescription className="text-meta">{about}</ItemDescription>
      </ItemContent>
      <ItemActions>{children}</ItemActions>
    </Item>
  )
}

export const startsWith: Filler<"account.starts"> = {
  id: "agents.starts-with",
  slot: "account.starts",
  Fill: NewThreads,
}
