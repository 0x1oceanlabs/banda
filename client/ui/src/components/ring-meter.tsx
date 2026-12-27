import { Meter as MeterPrimitive } from "@base-ui/react/meter"
import { cn } from "../lib/utils"

/** How full something is, in percent, as a small ring that fills
 * clockwise; `thin`, its line weighs as an icon's beside it. */
function RingMeter({
  className,
  value,
  thin = false,
  ...props
}: Omit<MeterPrimitive.Root.Props, "min" | "max"> & { thin?: boolean }) {
  const [radius, line] = thin ? [6.5, 1.35] : [6, 2]
  const around = 2 * Math.PI * radius
  const share = Math.min(100, Math.max(0, value)) / 100
  return (
    <MeterPrimitive.Root
      data-slot="ring-meter"
      value={value}
      className={cn("inline-flex size-4 shrink-0", className)}
      {...props}
    >
      <svg
        viewBox="0 0 16 16"
        aria-hidden="true"
        className="size-full -rotate-90"
      >
        <circle
          cx="8"
          cy="8"
          r={radius}
          fill="none"
          strokeWidth={line}
          className="stroke-current opacity-25"
        />
        <circle
          cx="8"
          cy="8"
          r={radius}
          fill="none"
          strokeWidth={line}
          strokeLinecap="round"
          strokeDasharray={around}
          strokeDashoffset={around * (1 - share)}
          className="stroke-current transition-[stroke-dashoffset]"
        />
      </svg>
    </MeterPrimitive.Root>
  )
}

export { RingMeter }
