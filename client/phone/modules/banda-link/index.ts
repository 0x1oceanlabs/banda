/**
 * The link's native module (ADR 0202, decision 4): `platform/link` across
 * UniFFI, with the device's seed kept by the system (decision 5). Each
 * function is one call of the crate; `src/link.ts` says what each is, and
 * `src/push.ts` those for pushes, which a system with no push service in
 * this build lacks.
 */
import { requireNativeModule } from "expo"

import type { Native } from "../../src/link"
import type { PushNative } from "../../src/push"

export default requireNativeModule<Native & PushNative>("BandaLink")
