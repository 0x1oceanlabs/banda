/**
 * The new window's one door (ADR 0188, decision 1): the layout the
 * Window draws where this device switched to it (`window/which.ts`),
 * built beside the one it knows until it does what that one does. Only
 * the Window's root takes it, and nothing here takes the old layout
 * (`architecture.test.ts`): what both need is the page's shared part.
 *
 *   draws   `NextBar`, the Bar, which the Person arranges in place;
 *           `Side`, the sidebar's place on the glass at the left, and
 *           `Card`, the one card beside it: the Group the focus is in;
 *           `Overview`, every open Task a card over it (Alt+O)
 *   says    `sidesOf`, what is drawn beside the card by the room it has
 */
export { Bar as NextBar, type BarEdit } from "./bar/Bar"
export { useBarEdit } from "./bar/edit"
export { Card } from "./Card"
export { Overview } from "./Overview"
export { Side } from "./Side"
export { sidesOf } from "./sides"
