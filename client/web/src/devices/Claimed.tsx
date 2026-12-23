/**
 * What an admin reads where a member's invitation was opened by a device
 * whose Person's ID this machine knows by another Banda (#5175): a Person
 * who set theirs up anew, or one whose ID someone else brought here first.
 * The machine cannot tell which, so it says whose the device says it is, by
 * the name it knew that ID by, and never who holds the device now; and
 * before the admin lets it in, that the device will have what was done here
 * under that ID.
 */
import type { Known } from "@banda/contract"
import type { Claimed } from "@banda/contract/network"
import { Caution } from "./Caution"

/** An invitation that waits for an admin, with what the machine knows the
 * ID by: the name it last had, and whether a member has it now. */
export type Claim = Claimed & Omit<Known, "owner">

export function ClaimedWords({
  claim,
  invited,
  at,
}: {
  claim: Claim
  /** The name the invitation gives its Person. */
  invited: string
  /** The machine's name. */
  at: string
}) {
  const { name, member } = claim
  // One an invitation gave no name, as before names were asked.
  const [who, whose] = name ? [name, `${name}'s`] : ["Someone", "theirs"]
  return (
    <div className="flex flex-col gap-3" data-claimed>
      <p className="text-ui">
        {`${who} ${member ? "is" : "was"} a member of ${at}. This device says it is ${whose}, but with a different Banda than before.`}
      </p>
      {member ? (
        <p className="text-ui">
          If {invited} set Banda up again, remove that member first, then make a
          new invitation.
        </p>
      ) : (
        <>
          <p className="text-ui">
            Let it in as {invited} only if {invited} told you{" "}
            {name === invited
              ? "they set Banda up again."
              : "this device is theirs."}
          </p>
          <Caution>
            This device will have all that was done on {at} as{" "}
            {name ?? "that member"}.
          </Caution>
        </>
      )}
    </div>
  )
}
