/**
 * The days of the Usage page (ADR 0216, decision 4), each a bar stacked by
 * Harness. A module of its own, loaded with the page: Recharts is the
 * heaviest part of the module.
 */
import {
  type ChartConfig,
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
} from "@banda/ui/components/chart"
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts"
import { type Day, type Series, dayOf } from "./usage"

/** A UTC day, as the chart's axis and tooltip name it. */
const dayWords = (day: number) =>
  new Date(day).toLocaleDateString("en", {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  })

export function DaysChart({
  days,
  partial,
  series,
  until,
  write,
}: {
  days: Day[]
  partial: boolean
  series: readonly Series[]
  /** The end of the days: the last is not over. */
  until: number
  write: (value: number) => string
}) {
  const config: ChartConfig = Object.fromEntries(
    series.map((s) => [s.key, { label: s.name, color: s.colour }])
  )
  const place = new Map(series.map((s, i) => [s.key, i]))
  const today = dayOf(until)
  const words = (day: number) => (day === today ? "Today" : dayWords(day))
  return (
    <ChartContainer
      config={config}
      className="mt-4 aspect-auto h-44 w-full @md/usage:h-52"
    >
      <BarChart
        data={days}
        margin={{ top: 6, right: 0, left: 0, bottom: 0 }}
        barCategoryGap={days.length > 7 ? 2 : 6}
      >
        <CartesianGrid vertical={false} />
        <XAxis
          dataKey="day"
          tick={{ fill: "var(--muted-foreground)" }}
          tickLine={false}
          axisLine={false}
          tickMargin={10}
          minTickGap={days.length > 7 ? 40 : 4}
          tickFormatter={words}
        />
        <YAxis
          tick={{ fill: "var(--muted-foreground)" }}
          tickLine={false}
          axisLine={false}
          width="auto"
          tickMargin={6}
          tickCount={3}
          tickFormatter={write}
        />
        <ChartTooltip
          // The top of the stack first, as the chart draws it.
          itemSorter={(item) => -(place.get(String(item.dataKey)) ?? 0)}
          content={
            <ChartTooltipContent
              indicator="line"
              className="min-w-44"
              labelFormatter={(_, payload) =>
                `${words(Number(payload[0]?.payload?.day))}, UTC`
              }
              value={write}
              total={partial ? "Subtotal" : "Total"}
            />
          }
        />
        {series.map((s, i) => (
          <Bar
            key={s.key}
            dataKey={s.key}
            stackId="1"
            fill={s.colour}
            stroke="var(--background)"
            strokeWidth={1}
            radius={i === series.length - 1 ? [3, 3, 0, 0] : 0}
            isAnimationActive={false}
          />
        ))}
      </BarChart>
    </ChartContainer>
  )
}
