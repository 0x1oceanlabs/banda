/**
 * The link's native module (ADR 0202, decision 4): `platform/link` across
 * UniFFI, with the device's seed kept by the system (decision 5). Each
 * function is one call of the crate; `src/link.ts` says what each is.
 */
import { requireNativeModule } from "expo"

import type { Native } from "../../src/link"

export default requireNativeModule<Native>("BandaLink")
