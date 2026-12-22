/**
 * The core as React reads it (ADR 0089, decision 1): all of `@banda/core`,
 * and the hooks and contexts that read it, which depend on `react` alone.
 * An App's view imports the core only from here (decision 11).
 */
export * from "../index"
export { HereContext, useHere } from "./here"
export {
  HostsContext,
  type Reach,
  useAnyHost,
  useAwayFor,
  useEngineOf,
  useHereNamed,
  useHosts,
  useHostsBy,
  useMachinesOf,
  useNamedOf,
  useNowOf,
  useOurs,
  usePaneOn,
  usePlaced,
  useReach,
  useShownNow,
  useMachineOf,
  useShownOf,
  useThisNamed,
  useWrittenFrom,
  unreached,
} from "./hosts"
export { MachinesContext, useMachines } from "./machines"
export {
  type Runs,
  type RunHere,
  RunContext,
  RunsContext,
  useRun,
  useRuns,
} from "./run"
export { useSelected, useStore } from "./store"
export {
  useQueue,
  useSaidWaiting,
  useSayWaiting,
  useWaiting,
  useWaitingFor,
  useWaitsOn,
} from "./waiting"
