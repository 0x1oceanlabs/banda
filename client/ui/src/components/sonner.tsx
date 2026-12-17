import type { ComponentProps, CSSProperties } from "react"
import { Toaster as Sonner, type ToasterProps } from "sonner"
import { toast } from "sonner"
import { useDark } from "../hooks/use-dark"

export { toast }
export type { ExternalToast, ToastT } from "sonner"

/** Sonner's own key to reach the toasts, `Alt+T`, is off: the Person's
 * keys are keys.toml's. Its region's name then is only this. */
const NO_KEY: string[] = []

/** The region's name, by which it is found too. */
const REGION = "Notifications"

/** Whether a toast shows on the page now: one is drawn only where the
 * window draws its {@link Toaster}, as no card in its place does. */
export const toastsShow = () =>
  document.querySelector(`[aria-label="${REGION}"]`) !== null

const TOKENS = {
  "--normal-bg": "var(--color-popover)",
  "--normal-text": "var(--color-popover-foreground)",
  "--normal-border": "var(--color-border)",
  "--border-radius": "var(--card-radius)",
} as CSSProperties

/** A toast's button, which wraps rather than leave the toast. */
const ANSWER =
  "h-auto! min-h-6 max-w-full py-1! text-left whitespace-normal! wrap-anywhere"

/** The edge says each toast's kind at a glance, as the Mark's colours do:
 * an error is `failed`'s, a warning `asking`'s. A toast floats, as the
 * Top layer does (ADR 0113, decision 4), its focus a ring over it. Its
 * row wraps: short buttons stay beside the words, a long one goes below
 * and wraps inside the toast (#1385). Its font is said, as Sonner's list
 * has the system's. Sonner's own rules outrank a class, hence the `!`. */
const OPTIONS: ToasterProps["toastOptions"] = {
  classNames: {
    toast:
      "flex-wrap! border-l-4! font-sans text-left shadow-float! focus-visible:ring-2 focus-visible:ring-ring/50 [&>[data-content]]:min-w-0 [&>[data-content]]:flex-[1_1_12rem]",
    actionButton: ANSWER,
    cancelButton: ANSWER,
    default: "border-l-foreground!",
    warning: "border-l-attention!",
    error: "border-l-destructive!",
    title: "line-clamp-2 text-ui",
    description: "text-meta text-muted-foreground!",
  },
}

/** Where the toasts stand: at the window's top right, below the bar
 * (ADR 0011, decision 2). */
const UNDER_BAR = { top: "calc(var(--bar-height) + 0.5rem)", right: "0.5rem" }

/**
 * shadcn's toaster, Sonner, in Banda's tokens (ADR 0048): the card is a
 * popover's, light or dark as the look is, below the bar.
 */
export function Toaster(props: ComponentProps<typeof Sonner>) {
  const dark = useDark()
  return (
    <Sonner
      theme={dark ? "dark" : "light"}
      position="top-right"
      offset={UNDER_BAR}
      hotkey={NO_KEY}
      customAriaLabel={REGION}
      style={TOKENS}
      toastOptions={OPTIONS}
      {...props}
    />
  )
}
