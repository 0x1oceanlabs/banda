/**
 * Settings → Installed Apps (ADR 0148, decision 3; #2115, B3): the Apps
 * installed on the machine picked under "Settings for", where each came
 * from, and what each asks its Person for, which one dialog changes; and
 * Add App…, which looks at an App in a git repository, shows what it is
 * and asks for, and installs it. They are the engine's, not a file's, so
 * the section calls the engine.
 */
import { useMemo, useState } from "react"
import type {
  InstalledApp,
  Installing,
  Looked,
  SettingGiven,
} from "@banda/contract/apps"
import { titleOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@banda/ui/components/field"
import { Input } from "@banda/ui/components/input"
import { RowFrame, Rows } from "@banda/ui/components/setting-row"
import { Spinner } from "@banda/ui/components/spinner"
import { useAct } from "@banda/ui/hooks/use-act"
import { useRead } from "@banda/ui/hooks/use-read"
import type { Section, SectionProps } from "@banda/ui/settings"
import { BlocksIcon, PlusIcon } from "lucide-react"

export const appsSection: Section = {
  id: "apps",
  title: "Installed Apps",
  icon: BlocksIcon,
  about:
    "The Apps installed on this machine, and what each asks you for. An Agent installs one, or you add one from its git repository.",
  machine: true,
  Body: InstalledApps,
}

/** Where an App came from, as the list says it: its repository without
 * the scheme and its folder there, or its folder on the machine. */
export function fromOf(app: Pick<InstalledApp, "from" | "git">): string {
  if (!app.git) return app.from
  const repository = app.git.address.replace(/^[a-z+]+:\/\//, "")
  return app.from === "." ? repository : `${repository}/${app.from}`
}

function InstalledApps({ engine, there }: SectionProps) {
  // Read again after an App is added here.
  const [round, setRound] = useState(0)
  const read = useMemo(
    () => () => engine.call("apps.installed", {}),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- a round reads again
    [engine, round]
  )
  const apps = useRead(read)
  // What a dialog here changed, over what was read: `apps.set` answers
  // the App as it is now.
  const [changed, setChanged] = useState<{
    of: typeof apps
    apps: Record<string, InstalledApp>
  }>({ of: apps, apps: {} })
  const [asking, setAsking] = useState<string>()
  const [adding, setAdding] = useState(false)

  if (apps.state === "loading") return <Spinner />
  if (apps.state === "refused")
    return <p className="text-ui text-destructive">{apps.refusal.message}</p>
  const now = changed.of === apps ? changed.apps : {}
  const list = apps.value.map((app) => now[app.id] ?? app)
  const asked = list.find((app) => app.id === asking)
  return (
    <>
      <div className="flex items-center gap-3">
        <span className="flex-1 text-ui text-muted-foreground">
          {list.length === 0 && "No Apps yet."}
        </span>
        <Button size="sm" variant="outline" onClick={() => setAdding(true)}>
          <PlusIcon />
          Add App…
        </Button>
      </div>
      {list.length > 0 && (
        <Rows>
          {list.map((app) => (
            <RowFrame
              key={app.id}
              dataKey={app.id}
              title={app.name}
              about={
                <>
                  <p>{`${app.version} · ${fromOf(app)}${app.runs ? "" : " · this Banda does not run this version"}`}</p>
                  {/* An engine from before it says none. */}
                  {tellsOf(app.tells ?? []) && (
                    <p className="truncate">{tellsOf(app.tells)}</p>
                  )}
                </>
              }
            >
              {app.settings.length > 0 && (
                <Button
                  size="sm"
                  variant="outline"
                  aria-label={`Settings of ${app.name}`}
                  onClick={() => setAsking(app.id)}
                >
                  Settings…
                </Button>
              )}
            </RowFrame>
          ))}
        </Rows>
      )}
      <Dialog
        open={asked !== undefined}
        onOpenChange={(open) => !open && setAsking(undefined)}
      >
        {asked && (
          <AppSettings
            engine={engine}
            app={asked}
            onChange={(app) =>
              setChanged({ of: apps, apps: { ...now, [app.id]: app } })
            }
            onClose={() => setAsking(undefined)}
          />
        )}
      </Dialog>
      <Dialog open={adding} onOpenChange={(open) => !open && setAdding(false)}>
        {adding && (
          <AddApp
            engine={engine}
            there={there}
            onClose={(added) => {
              setAdding(false)
              if (added) setRound((was) => was + 1)
            }}
          />
        )}
      </Dialog>
    </>
  )
}

/** What the Person typed for `setting`, if it is to be given: a value
 * that differs from what the App has. A secret's value is never said, so
 * its field starts empty, and left empty it keeps what was given; a plain
 * one emptied is given so, and the engine says it takes none. */
function typedOf(setting: SettingGiven, typed: string): string | undefined {
  const value = typed.trim()
  return value === (setting.value ?? "") ? undefined : value
}

type Typed = Record<string, string>

/** What each of `settings` has, as its field starts. */
function startOf(settings: SettingGiven[]): Typed {
  return Object.fromEntries(
    settings.map((setting) => [setting.name, setting.value ?? ""])
  )
}

/** Those of `settings` to give, of what was `typed`. */
function givenOf(settings: SettingGiven[], typed: Typed) {
  return settings.flatMap((setting) => {
    const value = typedOf(setting, typed[setting.name] ?? "")
    return value === undefined ? [] : [{ name: setting.name, value }]
  })
}

/** Each of an App's settings as a field, with what it is under it. A
 * secret that was given is not shown, and its empty field keeps it. */
function SettingFields({
  settings,
  typed,
  onType,
}: {
  settings: SettingGiven[]
  typed: Typed
  onType: (typed: Typed) => void
}) {
  return settings.map((setting) => (
    <Field key={setting.name}>
      <FieldLabel htmlFor={`app-setting-${setting.name}`}>
        {titleOf(setting.name)}
      </FieldLabel>
      <Input
        id={`app-setting-${setting.name}`}
        type={setting.secret ? "password" : "text"}
        value={typed[setting.name] ?? ""}
        onChange={(event) =>
          onType({ ...typed, [setting.name]: event.target.value })
        }
        placeholder={
          setting.secret && setting.given
            ? "Not shown. Type one to give another."
            : undefined
        }
        autoComplete="off"
        spellCheck={false}
      />
      <FieldDescription>{setting.about}</FieldDescription>
    </Field>
  ))
}

/** Where an App is from, and at which commit. */
function From({ app }: { app: Pick<InstalledApp, "from" | "git"> }) {
  return (
    <p className="text-meta text-muted-foreground">
      From {fromOf(app)}
      {app.git && ` at ${app.git.commit.slice(0, 7)}`}
    </p>
  )
}

/** The dialog of what `app` asks its Person for. Save gives those that
 * changed, one call each, and tells each as it is kept; the first refusal
 * stops it and says why. */
function AppSettings({
  engine,
  app,
  onChange,
  onClose,
}: {
  engine: SectionProps["engine"]
  app: InstalledApp
  onChange: (app: InstalledApp) => void
  onClose: () => void
}) {
  const [typed, setTyped] = useState(() => startOf(app.settings))
  const { busy, problem, act } = useAct()
  const given = givenOf(app.settings, typed)
  const canSave = !busy && given.length > 0
  const save = () =>
    act(async () => {
      for (const { name, value } of given)
        onChange(await engine.command("apps.set", { id: app.id, name, value }))
      onClose()
    })
  return (
    <DialogContent showCloseButton={false}>
      <DialogHeader>
        <DialogTitle>{app.name} settings</DialogTitle>
        <DialogDescription>{app.about}</DialogDescription>
      </DialogHeader>
      <form
        id="app-settings"
        onSubmit={(event) => {
          event.preventDefault()
          if (canSave) void save()
        }}
      >
        <FieldGroup>
          <SettingFields
            settings={app.settings}
            typed={typed}
            onType={setTyped}
          />
          {problem && <FieldError>{problem}</FieldError>}
        </FieldGroup>
      </form>
      <From app={app} />
      <DialogFooter>
        <Button variant="outline" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" form="app-settings" disabled={!canSave}>
          Save
        </Button>
      </DialogFooter>
    </DialogContent>
  )
}

/** What an App is, in a line each: what it shows, runs and keeps on the
 * machine `where`. */
export function declaresOf(
  app: Pick<Looked, "site" | "code" | "data">,
  where: string
): string[] {
  return [
    ...(app.site ? ["A site, shown in a Pane."] : []),
    app.code
      ? `It runs code on ${where}, and gives your Agents tools.`
      : `It runs no code on ${where}.`,
    app.data ? "It keeps data in each Project." : "It keeps no data.",
  ]
}

/** What an App `tells` the Agents that wait on it, as its row says it in a
 * line: the first two of the events it publishes, and how many more. */
export function tellsOf(tells: string[]): string | undefined {
  if (tells.length === 0) return undefined
  const more = tells.length - 2
  return `Agents can hear: ${[
    ...tells.slice(0, 2),
    ...(more > 0 ? [`And ${more} more.`] : []),
  ].join(" ")}`
}

/** Add App…: a git repository's address first, which the engine looks at;
 * then what the App there is, what it asks for, where it is from and what
 * it declares, and Add installs it. One installed already is installed
 * again, at what the repository has now. `onClose` says whether one was
 * added. */
function AddApp({
  engine,
  there,
  onClose,
}: {
  engine: SectionProps["engine"]
  there: string | undefined
  onClose: (added: boolean) => void
}) {
  const [address, setAddress] = useState("")
  const [looked, setLooked] = useState<Looked>()
  const [typed, setTyped] = useState<Typed>({})
  const { busy, problem, act } = useAct()
  const git = address.trim()
  const look = () =>
    act(async () => {
      const app = await engine.call("apps.look", { git })
      setTyped(startOf(app.settings))
      setLooked(app)
    })
  // The Projects the App added is turned off in, with why.
  const [off, setOff] = useState<Installing["off"]>()
  // What was looked at is what is installed: its repository, at the
  // commit that was read.
  const add = (app: Looked) =>
    act(async () => {
      const given = givenOf(app.settings, typed)
      const added = await engine.command("apps.install", {
        // A look by a repository's address answers it with its commit.
        git: app.git!.address,
        at: app.git!.commit,
        settings: Object.fromEntries(
          given.map(({ name, value }) => [name, value])
        ),
      })
      if (added.off.length === 0) onClose(true)
      else setOff(added.off)
    })
  // Add waits for each thing the App asks for; a secret it has already
  // may stay as it is.
  const lacks = (looked?.settings ?? []).some(
    (setting) =>
      (typed[setting.name] ?? "").trim() === "" &&
      !(setting.secret && setting.given)
  )
  const canGo = !busy && (looked ? !lacks : git !== "")
  const verb = looked?.installed ? "Update" : "Add"
  return (
    <DialogContent
      showCloseButton={false}
      className="max-h-[85vh] overflow-y-auto"
    >
      <DialogHeader>
        <DialogTitle>
          {looked ? `${verb} ${looked.name}` : "Add an App"}
        </DialogTitle>
        <DialogDescription>
          {looked
            ? looked.about
            : "An App is a git repository: paste its address, and see what it is before it is installed."}
        </DialogDescription>
      </DialogHeader>
      <form
        id="add-app"
        onSubmit={(event) => {
          event.preventDefault()
          if (canGo && !off) void (looked ? add(looked) : look())
        }}
      >
        <FieldGroup>
          {looked ? (
            <SettingFields
              settings={looked.settings}
              typed={typed}
              onType={setTyped}
            />
          ) : (
            <Field>
              <FieldLabel htmlFor="app-address">Repository</FieldLabel>
              <Input
                id="app-address"
                value={address}
                onChange={(event) => setAddress(event.target.value)}
                placeholder="https://github.com/owner/name"
                autoComplete="off"
                spellCheck={false}
                disabled={busy}
                autoFocus
              />
            </Field>
          )}
          {problem && <FieldError>{problem}</FieldError>}
          {off && (
            <FieldError>
              {`It is installed, and turned off in ${off.length === 1 ? "a Project" : `${off.length} Projects`}: ${off[0]!.why}`}
            </FieldError>
          )}
        </FieldGroup>
      </form>
      {looked && (
        <div className="flex flex-col gap-1 text-meta text-muted-foreground">
          <From app={looked} />
          {declaresOf(looked, there ?? "this machine").map((line) => (
            <p key={line}>{line}</p>
          ))}
          {(looked.tells ?? []).length > 0 && (
            <>
              <p id="app-tells" className="text-foreground">
                Your Agents can hear what happens in it:
              </p>
              <ul aria-labelledby="app-tells" className="list-disc pl-4">
                {looked.tells.map((about, at) => (
                  <li key={at}>{about}</li>
                ))}
              </ul>
            </>
          )}
          {looked.installed && (
            <p>
              {looked.installed === looked.version
                ? `${looked.version} is installed.`
                : `${looked.installed} is installed; this is ${looked.version}.`}
            </p>
          )}
        </div>
      )}
      <DialogFooter>
        {off ? (
          <Button onClick={() => onClose(true)}>Close</Button>
        ) : (
          <>
            <Button variant="outline" onClick={() => onClose(false)}>
              Cancel
            </Button>
            <Button type="submit" form="add-app" disabled={!canGo}>
              {busy && <Spinner />}
              {looked ? verb : "Next"}
            </Button>
          </>
        )}
      </DialogFooter>
    </DialogContent>
  )
}
