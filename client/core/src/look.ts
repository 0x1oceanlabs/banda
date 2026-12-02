/**
 * The look a client follows (ADR 0007; ADR 0100, decision 1), kept as a
 * store: none until the first comes, and where nothing gives one, so each
 * reader takes Banda's own. Its owner makes it and gives it each new look,
 * from wherever its client hears one; the core makes none itself.
 */
import { fileOf, type Look, type ModuleFile } from "@banda/contract/look"
import { Store } from "./store"

export class KeptLook extends Store<Look | null> {
  constructor() {
    super(null)
  }

  /** A module's settings file as the look resolves it now; its `before`
   * till the first look comes. */
  file<T>(file: ModuleFile<T>): T {
    const look = this.get()
    return look ? fileOf(look.files, file) : file.before
  }
}
