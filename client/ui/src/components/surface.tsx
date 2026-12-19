/**
 * A tile's surface, the kit's `.b-tile`: its corner, its line, its ground
 * and its shadow, each a token of the theme. The new window's card, a
 * Task's own window and the old window's tile draw on it, and no other
 * place writes it (#4425; `client/web/src/surface.test.ts`).
 */
export const SURFACE =
  "rounded-tile border-(length:--tile-border) border-focus-inactive bg-tile shadow-tile"
