import { useEffect, useState } from "react"

/** Whether what draws it did so a while ago, when what it reads mostly
 * came. */
export function useLate() {
  const [late, setLate] = useState(false)
  useEffect(() => {
    const after = setTimeout(() => setLate(true), 1000)
    return () => clearTimeout(after)
  }, [])
  return late
}
