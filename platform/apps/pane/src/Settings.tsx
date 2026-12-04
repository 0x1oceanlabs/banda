/**
 * Settings → Installed Apps (ADR 0148, decision 3; #2115, B3): the Apps
 * installed on the machine picked under "Settings for", where each came
 * from, and what each asks its Person for, which one dialog changes. They
 * are the engine's, not a file's, so the section calls the engine.
 */
import { useMemo, useState } from "react"
import type { InstalledApp, SettingGiven } from "@banda/contract/apps"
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
import { BlocksIcon } from "lucide-react"

export const appsSection: Section = {
  id: "apps",
  title: "Installed Apps",
  icon: BlocksIcon,
  about:
    "The Apps installed on this machine, and what each asks you for. An Agent installs one, or you do: banda app install.",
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

function InstalledApps({ engine }: SectionProps) {
  const read = useMemo(() => () => engine.call("apps.installed", {}), [engine])
  const apps = useRead(read)
  // What a dialog here changed, over what was read: `apps.set` answers
  // the App as it is now.
  const [changed, setChanged] = useState<{
    of: typeof apps
    apps: Record<string, InstalledApp>
  }>({ of: apps, apps: {} })
  const [asking, setAsking] = useState<string>()

  if (apps.state === "loading") return <Spinner />
  if (apps.state === "refused")
    return <p className="text-ui text-destructive">{apps.refusal.message}</p>
  if (apps.value.length === 0)
    return <p className="text-ui text-muted-foreground">No Apps yet.</p>
  const now = changed.of === apps ? changed.apps : {}
  const list = apps.value.map((app) => now[app.id] ?? app)
  const asked = list.find((app) => app.id === asking)
  return (
    <>
      <Rows>
        {list.map((app) => (
          <RowFrame
            key={app.id}
            dataKey={app.id}
            title={app.name}
            about={`${app.version} · ${fromOf(app)}${app.runs ? "" : " · this Banda does not run this version"}`}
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

/** The dialog of what `app` asks its Person for: each setting a field,
 * with what it is under it. Save gives those that changed, one call
 * each, and tells each as it is kept; the first refusal stops it and
 * says why. */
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
  const [typed, setTyped] = useState<Record<string, string>>(() =>
    Object.fromEntries(
      app.settings.map((setting) => [setting.name, setting.value ?? ""])
    )
  )
  const { busy, problem, act } = useAct()
  const given = app.settings.flatMap((setting) => {
    const value = typedOf(setting, typed[setting.name] ?? "")
    return value === undefined ? [] : [{ name: setting.name, value }]
  })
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
          {app.settings.map((setting) => (
            <Field key={setting.name}>
              <FieldLabel htmlFor={`app-setting-${setting.name}`}>
                {titleOf(setting.name)}
              </FieldLabel>
              <Input
                id={`app-setting-${setting.name}`}
                type={setting.secret ? "password" : "text"}
                value={typed[setting.name] ?? ""}
                onChange={(event) =>
                  setTyped({ ...typed, [setting.name]: event.target.value })
                }
                placeholder={
                  setting.secret
                    ? "Not shown. Type one to give another."
                    : undefined
                }
                autoComplete="off"
                spellCheck={false}
              />
              <FieldDescription>{setting.about}</FieldDescription>
            </Field>
          ))}
          {problem && <FieldError>{problem}</FieldError>}
        </FieldGroup>
      </form>
      <p className="text-meta text-muted-foreground">
        From {fromOf(app)}
        {app.git && ` at ${app.git.commit.slice(0, 7)}`}
      </p>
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
