/** This machine's power, as its engine says it on `machine.power`: the
 * Window's hosts hear only the others' (`Shown.power`). */
import type { Engine } from "@banda/contract"
import type { Power } from "@banda/contract/machines"
import { cleanPower, hearPower } from "@banda/core"
import { useEffect, useState } from "react"

/** What `engine` says of its machine's power, for as long as it is drawn;
 * none before it says, from an engine older than it, or with no engine. */
export function usePower(engine: Engine | undefined): Power | undefined {
  const [power, setPower] = useState<Power>()
  useEffect(() => {
    if (!engine) return
    const stop = hearPower(
      engine,
      (said) => setPower(cleanPower(said)),
      () => setPower(undefined)
    )
    return () => {
      stop()
      setPower(undefined)
    }
  }, [engine])
  return power
}
