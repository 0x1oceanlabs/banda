/**
 * The Window's layout (ADR 0188, #5010). Only its root takes this
 * module. A Task's own window shares the card's controls via `card/`.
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
