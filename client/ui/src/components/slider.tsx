import { Slider as SliderPrimitive } from "@base-ui/react/slider"
import { cn } from "../lib/utils"

/** One number between two, set by dragging, as shadcn/ui draws it. */
function Slider({
  className,
  value,
  onChange,
  "aria-label": label,
  ...props
}: Omit<
  SliderPrimitive.Root.Props<number>,
  "value" | "onValueChange" | "onChange"
> & {
  value: number
  onChange: (value: number) => void
}) {
  return (
    <SliderPrimitive.Root
      data-slot="slider"
      value={value}
      aria-label={label}
      onValueChange={(value) => onChange(Number(value))}
      className={cn("w-full", className)}
      {...props}
    >
      <SliderPrimitive.Control className="flex h-5 w-full touch-none items-center select-none">
        <SliderPrimitive.Track className="relative h-1.5 w-full rounded-full bg-foreground/10">
          <SliderPrimitive.Indicator
            data-slot="slider-indicator"
            className="rounded-full bg-primary"
          />
          <SliderPrimitive.Thumb
            data-slot="slider-thumb"
            // The input the slider is, named as the slider is.
            getAriaLabel={label ? () => label : undefined}
            className="size-4 rounded-full border border-primary bg-background shadow-float outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
          />
        </SliderPrimitive.Track>
      </SliderPrimitive.Control>
    </SliderPrimitive.Root>
  )
}

export { Slider }
