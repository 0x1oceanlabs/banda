import { useCallback, useState } from "react"
import { problem as problemOf } from "@banda/ui/lib/words"

/**
 * `useAct` for what one `step` of the menu asks and a step back takes back:
 * from then on it is not busy, and says nothing of how that ended. For a
 * question alone: a command that was sent holds the menu till it answers.
 */
export function useActAt(step: object) {
  const [last, setLast] = useState<{ step: object; problem?: string }>()
  const mine = last?.step === step ? last : undefined
  const act = async <T>(run: () => Promise<T>): Promise<T | undefined> => {
    const asked = { step }
    const end = (as?: typeof last) =>
      setLast((last) => (last === asked ? as : last))
    setLast(asked)
    try {
      const got = await run()
      end()
      return got
    } catch (error) {
      end({ step, problem: problemOf(error) })
      return undefined
    }
  }
  /** Says at `step`, one it went on to, what was refused. */
  const refuse = (step: object, error: unknown) =>
    setLast({ step, problem: problemOf(error) })
  /** Lets go of what was refused; one still asked goes on. */
  const clear = useCallback(
    () => setLast((last) => (last?.problem === undefined ? last : undefined)),
    []
  )
  const problem = mine?.problem
  return {
    busy: mine !== undefined && problem === undefined,
    problem,
    act,
    refuse,
    clear,
  }
}
