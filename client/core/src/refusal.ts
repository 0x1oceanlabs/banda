/** A host's refusal when a device pairs or connects again. */
import type { Address, Refusal, Status } from "@banda/contract"

/** A new admission can still be on its way. Only a signed refusal from
 * the expected machine can mean that, and a revocation is final. */
export const canConfirmAdmission = (status: Status): boolean =>
  status.state === "refused" &&
  status.signed === true &&
  !status.another &&
  status.refusal.code === "forbidden"

// A successful retry can otherwise leave no trace of the refusal that
// led to it. Keep only the device ID of the latest address request. An
// older one can finish later, after the machine has come back.
export const pairingLog = (
  machine: string,
  address: () => Promise<Address>
) => {
  let latest = 0
  let device: string | undefined
  return {
    address: async () => {
      const request = ++latest
      const at = await address()
      if (request === latest) device = "door" in at ? at.door.device : undefined
      return at
    },
    refused: ({ code, message: words }: Refusal) => {
      // The words may be another machine's. Keep them to one bounded line.
      const message = typeof words === "string" ? words.slice(0, 512) : ""
      const why =
        typeof code === "string" && /^[a-z_]{1,64}$/.test(code)
          ? code
          : "unknown"
      return `machine=${JSON.stringify(machine)} device=${device ?? "unknown"} code=${why} words=${JSON.stringify(message)}`
    },
  }
}
