/** Sending a message that says no to the Question its Person saw. */
import { lacks, Refused } from "@banda/contract"

/** Sends a message by `send`, which names the Question `no` answers, if it
 * says one: the engine says no to it with the message, in one step
 * (#4071). An engine from before it takes `asked` refuses the whole: the
 * no goes to it by `answer` first, then the message. */
export async function sendSaying<No extends { item: string }, Sent>(
  no: No | undefined,
  send: (asked?: string) => Promise<Sent>,
  answer: (no: No) => Promise<unknown>
): Promise<Sent> {
  if (!no) return send()
  try {
    return await send(no.item)
  } catch (error) {
    if (!(error instanceof Refused) || !lacks(error.refusal, "asked"))
      throw error
  }
  await answer(no)
  return send()
}
