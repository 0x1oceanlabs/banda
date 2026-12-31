import {
  CircleAlertIcon,
  CircleCheckIcon,
  InfoIcon,
  TriangleAlertIcon,
} from "lucide-react"
import type { ComponentProps, CSSProperties } from "react"
import { Toaster as Sonner, type ToasterProps } from "sonner"
import { toast } from "sonner"
import { useDark } from "../hooks/use-dark"
import { Spinner } from "./spinner"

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

/** A toast is the kit's card, with no coloured edge (#4436, Roma's 2A):
 * an error says so by its icon, in `failed`'s colour, a warning in
 * `asking`'s, as the Mark's colours do. Its × stands on its corner while
 * the pointer is on it or the × has focus, and always on a screen with
 * no pointer to rest. It floats, as the Top layer does (ADR 0113,
 * decision 4), its focus a ring over it. Its row wraps: short buttons
 * stay beside the words, a long one goes below and wraps inside the
 * toast (#1385). The front one has none of Sonner's unseen strip above
 * it: that joins it to a toast before it, and there is none, so it only
 * took the clicks meant for what stands there, as Quick Look's buttons.
 * Its font is said, as Sonner's list has the system's.
 * Sonner's own rules outrank a class, hence the `!`. */
const OPTIONS: ToasterProps["toastOptions"] = {
  classNames: {
    toast:
      "group/toast flex-wrap! font-sans text-left shadow-float! data-[front=true]:after:hidden focus-visible:ring-2 focus-visible:ring-ring/50 [&>[data-content]]:min-w-0 [&>[data-content]]:flex-[1_1_12rem]",
    actionButton: ANSWER,
    cancelButton: ANSWER,
    closeButton:
      "opacity-0 transition-opacity! duration-(--dur-fast)! ease-(--ease)! group-hover/toast:opacity-100 focus-visible:opacity-100 [@media(hover:none)]:opacity-100",
    title: "line-clamp-2 text-ui",
    description: "text-meta whitespace-pre-line text-muted-foreground!",
  },
}

/** Each kind's icon, shadcn's: only its colour says more. */
const ICONS: ToasterProps["icons"] = {
  success: <CircleCheckIcon className="size-4" />,
  info: <InfoIcon className="size-4" />,
  warning: <TriangleAlertIcon className="size-4 text-attention" />,
  error: <CircleAlertIcon className="size-4 text-destructive" />,
  loading: <Spinner />,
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
      icons={ICONS}
      closeButton
      {...props}
    />
  )
}
