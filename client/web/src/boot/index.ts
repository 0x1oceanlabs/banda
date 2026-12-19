/**
 * The device, as the page reaches it (ADR 0089, decisions 2 and 4): the
 * one import for its callers. On the desktop its adapter is
 * `desktop.ts`, over what the preload gives on `window.banda`. A browser
 * has none: there each part does nothing, but this machine's engine,
 * which is the door that served the page, and the look, which is that
 * machine's (`browser.ts`; ADR 0124, SE5; ADR 0146, decision 4).
 */
import { device as page } from "./desktop"
import { phoneParts } from "./phone"

export { ELSEWHERE } from "./desktop"

/** The device the page runs on: the desktop's adapter, a browser's parts
 * in it, but for those the phone's app holds where the page runs in it
 * (`phone.ts`, #4354). */
export const device: typeof page = phoneParts
  ? { ...page, ...phoneParts, hosts: { ...page.hosts, ...phoneParts.hosts } }
  : page
