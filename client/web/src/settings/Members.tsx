/**
 * A machine's Members in Settings → Machines (ADR 0179, decisions 1, 3
 * and 15; variant A of the mock, Roma 2026-12-09): its members, each with
 * their role, hidden while its one member is its owner; and "Invite a
 * member", an invitation with a role. An admin changes a role and removes
 * a member; another reads the list. The engine decides each: the page
 * shows its refusal in the row, as the last admin's.
 *
 * Who is an admin here the engine says: it marks the caller's own entry
 * (`you`). `network.list`, an admin's alone, says only how many devices
 * each has. The owner's row has no role control and no Remove until Roma
 * decides what may be done to the owner (#2771).
 */
import { useCallback, useEffect, useState } from "react"
import type { Engine, Member, Role } from "@banda/contract"
import type { Listed } from "@banda/contract/network"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@banda/ui/components/select"
import { RowFrame } from "@banda/ui/components/setting-row"
import { EllipsisIcon } from "lucide-react"
import { InviteDialog } from "../devices/InviteDialog"
import { failedWords } from "./machines"
import {
  removeWords,
  ROLE_WORDS,
  ROLES,
  type ShownMember,
  shownMembers,
  yourRole,
} from "./members"

/** A machine's members as its engine said them, and how many devices
 * each has where it lets this device read its devices: an admin's. */
export type MembersRead = {
  engine: Engine
  members: Member[]
  listed?: Listed
}

/**
 * The members of the machine whose engine is `engine`, read while `on`,
 * and again by `again`, after a change; what was read stays meanwhile.
 * None where it has no members to say, as an engine from before them.
 */
export function useMembers(engine: Engine, on = true) {
  const [round, setRound] = useState(0)
  const [read, setRead] = useState<MembersRead>()
  useEffect(() => {
    if (!on) return
    let live = true
    void Promise.allSettled([
      engine.call("members.list", {}),
      engine.call("network.list", {}),
    ]).then(([members, listed]) => {
      if (!live || members.status !== "fulfilled") return
      setRead({
        engine,
        members: members.value,
        ...(listed.status === "fulfilled" && { listed: listed.value }),
      })
    })
    return () => {
      live = false
    }
  }, [engine, on, round])
  const again = useCallback(() => setRound((n) => n + 1), [])
  return { read: read?.engine === engine ? read : undefined, again }
}

/** What a machine's row says of the caller there, beside its state: "you
 * are admin", while the machine has members besides them. */
export const youAreWords = (read: MembersRead | undefined) => {
  const role = read && read.members.length > 1 && yourRole(read.members)
  return role ? `you are ${role}` : undefined
}

/**
 * The Members of the machine `name`, whose engine is `engine`, as its
 * engine said them (`read`, `again` to read them anew), as rows with a
 * `data-key` each, for the card around them to pad.
 */
export function Members({
  engine,
  name,
  read,
  again,
}: {
  engine: Engine
  name: string
  read: MembersRead | undefined
  again: () => void
}) {
  const [inviting, setInviting] = useState(false)
  // What the engine refused of the last change, and whose row it was.
  const [refused, setRefused] = useState<{ person: string; words: string }>()
  const [removing, setRemoving] = useState<string>()
  const [busy, setBusy] = useState(false)
  if (!read) return null
  const admin = yourRole(read.members) === "admin"
  const { listed } = read
  const shown = shownMembers(read.members, listed?.devices)
  const act = (person: string, run: () => Promise<unknown>) => {
    setBusy(true)
    setRefused(undefined)
    void run()
      .catch((error: unknown) =>
        setRefused({ person, words: failedWords(error) })
      )
      .finally(() => {
        setBusy(false)
        again()
      })
  }
  return (
    <>
      {/* Hidden while the owner is the one member (variant A). */}
      {shown.length > 1 && (
        <div data-key="members" className="flex flex-col px-4 pt-3">
          <p className="pb-1 text-meta text-muted-foreground">Members</p>
          {shown.map((member) => (
            <MemberRow
              key={member.person}
              member={member}
              name={name}
              admin={admin}
              busy={busy}
              refused={
                refused?.person === member.person ? refused.words : undefined
              }
              removing={removing === member.person}
              onRole={(role) =>
                act(member.person, () =>
                  engine.command("members.role", {
                    person: member.person,
                    role,
                  })
                )
              }
              onRemoving={(on) => setRemoving(on ? member.person : undefined)}
              onRemove={() => {
                setRemoving(undefined)
                act(member.person, () =>
                  engine.command("members.remove", { person: member.person })
                )
              }}
            />
          ))}
        </div>
      )}
      {admin && (
        <RowFrame
          dataKey="members.invite"
          title="Invite a member"
          about="A link for one Person, with the role you give."
        >
          <Button size="sm" variant="outline" onClick={() => setInviting(true)}>
            Invite…
          </Button>
        </RowFrame>
      )}
      {inviting && (
        <InviteDialog
          at={{ engine, name }}
          others={[]}
          relay={listed?.relay}
          member
          onClose={() => {
            setInviting(false)
            again()
          }}
        />
      )}
    </>
  )
}

/** One member's row: who, their role, and an admin's Remove, which asks
 * once in the row. */
function MemberRow({
  member,
  name,
  admin,
  busy,
  refused,
  removing,
  onRole,
  onRemoving,
  onRemove,
}: {
  member: ShownMember
  name: string
  admin: boolean
  busy: boolean
  refused?: string
  removing: boolean
  onRole: (role: Role) => void
  onRemoving: (on: boolean) => void
  onRemove: () => void
}) {
  // The owner's role is shown, and changed nowhere until Roma decides.
  const controls = admin && !member.owner
  return (
    <div
      data-member={member.role}
      className="flex items-center gap-3 border-t py-2 first-of-type:border-t-0"
    >
      <span
        aria-hidden
        className="flex size-6 shrink-0 items-center justify-center rounded-full bg-muted text-meta font-medium"
      >
        {member.called.charAt(0).toUpperCase()}
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate text-ui font-medium">{member.title}</div>
        {removing ? (
          <div className="text-meta text-muted-foreground">
            {removeWords(member, name)}
          </div>
        ) : refused ? (
          <div role="alert" className="text-meta text-destructive">
            {refused}
          </div>
        ) : (
          member.about && (
            <div className="text-meta text-muted-foreground">
              {member.about}
            </div>
          )
        )}
      </div>
      {removing ? (
        <span className="flex shrink-0 items-center gap-1">
          <Button
            size="sm"
            variant="ghost"
            disabled={busy}
            onClick={() => onRemoving(false)}
          >
            Cancel
          </Button>
          <Button
            size="sm"
            variant="destructive"
            disabled={busy}
            onClick={onRemove}
          >
            Remove
          </Button>
        </span>
      ) : controls ? (
        <span className="flex shrink-0 items-center gap-1">
          <Select
            value={member.role}
            disabled={busy}
            onValueChange={(role) => role && onRole(role as Role)}
          >
            <SelectTrigger
              size="sm"
              aria-label={`${member.called}'s role`}
              className="min-w-24"
            >
              <SelectValue>
                {(role: Role | null) => (role ? ROLE_WORDS[role] : "…")}
              </SelectValue>
            </SelectTrigger>
            <SelectContent>
              {ROLES.map((role) => (
                <SelectItem key={role} value={role}>
                  {ROLE_WORDS[role]}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <DropdownMenu>
            <DropdownMenuTrigger
              render={
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={`More for ${member.called}`}
                  disabled={busy}
                />
              }
            >
              <EllipsisIcon />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-auto min-w-40">
              <DropdownMenuItem
                variant="destructive"
                onClick={() => onRemoving(true)}
              >
                Remove…
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </span>
      ) : (
        <span className="shrink-0 text-meta text-muted-foreground">
          {ROLE_WORDS[member.role]}
        </span>
      )}
    </div>
  )
}
