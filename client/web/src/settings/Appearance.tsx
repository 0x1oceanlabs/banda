/**
 * Settings → Appearance (ADR 0100, decision 6): the theme, as cards with
 * a small picture of each, and under them this device's mode, glass,
 * corners and accent. The rest of look.toml is the schema's rows under
 * these. The cards and the mode are the Banda menu's rows (`../menu/theme`),
 * and each control writes its key of look.toml, as the menu does.
 *
 * A device with no pick of a theme, a browser tab or the phone, shows
 * its machine's look (ADR 0146, decision 4): there the section says
 * whose look it is and the theme's name, and has no control
 * (`ShownLook`).
 */
import type { CSSProperties } from "react"
import type { JsonValue } from "@banda/contract"
import type { Look, Preview } from "@banda/contract/look"
import { type Row, tomlOf } from "@banda/contract/settings"
import { useHereNamed } from "@banda/core/react"
import { Choice, Group, RowFrame, Rows } from "@banda/ui/components/setting-row"
import { Switch } from "@banda/ui/components/switch"
import { useWrite } from "@banda/ui/hooks/use-write"
import { useLook } from "@banda/ui/lib/look"
import { cn } from "@banda/ui/lib/utils"
import type { SectionProps } from "@banda/ui/settings"
import { CheckIcon } from "lucide-react"
import { useLookSettings, useThemes } from "../look"
import {
  schemeRows,
  type ThemeCard,
  themeCards,
  themeDetail,
  themeNowOf,
} from "../menu/theme"
import {
  ACCENT_ROW,
  ACCENTS,
  accentOf,
  accentValue,
  CORNERS,
  CORNERS_ROW,
  cornersOf,
  GLASS_ROW,
  LOOK,
  MODE_ROW,
  pictured,
  THEME_ROW,
  THEMES_OWN,
} from "./appearance-keys"
import { onThisDevice } from "./machine-settings"

const whole = (look: Look) => look

/** One key of look.toml, as a row of the page's own reads and writes it:
 * `set` with no value takes the Person's line out. */
function useKey(row: Row) {
  const setting = useLookSettings()[LOOK]?.[row.key]
  const { refused, write } = useWrite({ against: setting?.value })
  const reset = () => write(onThisDevice.reset(LOOK, row.key))
  const set = (value?: JsonValue) =>
    value === undefined
      ? reset()
      : write(onThisDevice.set(LOOK, row.key, tomlOf(value)))
  return { setting, refused, set, reset }
}

export function Appearance({ lit }: SectionProps) {
  const now = themeNowOf(useLook(whole, null))
  // Asked as the section shows: a theme's folder may have come since.
  const cards = themeCards(now, useThemes(true))
  const theme = useKey(THEME_ROW)
  const mode = useKey(MODE_ROW)
  const glass = useKey(GLASS_ROW)
  const corners = useKey(CORNERS_ROW)
  const accent = useKey(ACCENT_ROW)
  const frame = (row: Row, key: ReturnType<typeof useKey>) => ({
    dataKey: row.key,
    lit: lit === row.key,
    title: row.title,
    about: row.about,
    file: LOOK,
    from: key.setting?.from,
    onReset: key.reset,
    wrong: key.refused,
  })
  // The system first, as the three stand side by side.
  const schemes = schemeRows(now)
    .map((row) => ({
      value: row.value,
      words: row.value === "system" ? "System" : row.title,
    }))
    .sort((a, b) => Number(b.value === "system") - Number(a.value === "system"))
  const accentNow = accentOf(accent.setting)
  return (
    <>
      <div className="flex flex-col gap-1.5">
        <h2 className="px-1 text-meta font-medium text-muted-foreground">
          {THEME_ROW.title}
        </h2>
        <div
          role="radiogroup"
          aria-label={THEME_ROW.title}
          data-key={THEME_ROW.key}
          className="grid grid-cols-2 items-start gap-3 @xl:grid-cols-4"
        >
          {cards.map((card) => (
            <Card
              key={card.value}
              card={card}
              onPick={() => theme.set(card.value)}
            />
          ))}
        </div>
        {theme.refused.map((message) => (
          <p key={message} role="alert" className="text-meta text-destructive">
            {message}
          </p>
        ))}
      </div>
      <Group title="This device">
        <RowFrame {...frame(MODE_ROW, mode)}>
          {schemes.length > 0 ? (
            <Choice
              label={MODE_ROW.title}
              options={schemes}
              value={now.mode}
              onPick={mode.set}
            />
          ) : (
            <span className="text-meta text-muted-foreground">
              This theme is {now.only ?? "one scheme"} only
            </span>
          )}
        </RowFrame>
        <RowFrame {...frame(GLASS_ROW, glass)}>
          <Switch
            label={GLASS_ROW.title}
            on={glass.setting?.value === true}
            onChange={glass.set}
          />
        </RowFrame>
        <RowFrame {...frame(CORNERS_ROW, corners)}>
          <Choice
            label={CORNERS_ROW.title}
            options={[...CORNERS]}
            value={cornersOf(corners.setting)}
            onPick={(picked) =>
              corners.set(picked === THEMES_OWN ? undefined : picked)
            }
          />
        </RowFrame>
        <RowFrame {...frame(ACCENT_ROW, accent)}>
          <div
            role="radiogroup"
            aria-label={ACCENT_ROW.title}
            className="flex gap-2"
          >
            {ACCENTS.map((one) => (
              <button
                key={one.title}
                type="button"
                role="radio"
                aria-checked={one === accentNow}
                aria-label={one.title}
                title={one.title}
                onClick={() =>
                  accent.set(
                    accentValue(
                      one,
                      document.documentElement.classList.contains("dark")
                    )
                  )
                }
                className="size-5 rounded-full outline-offset-2 outline-focus aria-checked:outline-2"
                style={{ background: `var(--${one.token})` }}
              />
            ))}
          </div>
        </RowFrame>
      </Group>
    </>
  )
}

/** Whose look a device with no pick of its own shows, in the section's
 * words: the machine's that serves it, by its name once its engine said
 * it. */
export function shownLookWords(machine?: string): string {
  return machine
    ? `This device shows ${machine}'s look. Change the theme in Banda's window on ${machine}.`
    : "This device shows its machine's look. Change the theme in Banda's window there."
}

/** Appearance in a device with no pick of a theme (ADR 0146, decision 4;
 * #2111): whose look it shows and the theme in force, as the Banda menu
 * says it, to read. It writes nothing, so it has no control. */
export function ShownLook() {
  const machine = useHereNamed()?.name
  const now = themeNowOf(useLook(whole, null))
  return (
    <>
      <p data-shown-look="" className="text-ui text-muted-foreground">
        {shownLookWords(machine)}
      </p>
      <Rows>
        <div
          data-key={THEME_ROW.key}
          className="flex items-baseline gap-3 px-4 py-3 text-ui"
        >
          <span className="flex-1 font-medium">{THEME_ROW.title}</span>
          <span className="min-w-0 text-right text-muted-foreground">
            {themeDetail(now)}
          </span>
        </div>
      </Rows>
    </>
  )
}

/** A theme to pick: its picture, its name and what it is; the one in
 * force ringed in the focus colour, and checked. */
function Card({ card, onPick }: { card: ThemeCard; onPick: () => void }) {
  const left = card.light ?? card.dark
  const right = card.dark ?? card.light
  return (
    <button
      type="button"
      role="radio"
      aria-checked={card.current}
      data-theme={card.value}
      onClick={onPick}
      className={cn(
        "flex min-w-0 flex-col gap-2 rounded-card p-1.5 pb-2 text-left hover:bg-accent/60",
        card.current && "inset-ring-2 inset-ring-focus"
      )}
    >
      <span
        aria-hidden
        className="flex h-20 w-full overflow-hidden rounded-control border bg-desk"
      >
        {left && <Half of={left} side="left" />}
        {right && <Half of={right} side="right" />}
      </span>
      <span className="flex min-w-0 flex-col px-1">
        <span className="flex items-center gap-1.5 text-ui font-medium">
          <span className="truncate">{card.title}</span>
          {card.current && (
            <CheckIcon className="ml-auto size-3.5 shrink-0 text-focus" />
          )}
        </span>
        <span className="text-meta text-muted-foreground">{card.line}</span>
      </span>
    </button>
  )
}

/** A half of a theme's picture: the desk, and on it the panel and a tile
 * in focus with two lines of text on the left, the tile's other end and
 * a button on the right. It is drawn with Banda UI's own names, which
 * are the theme's inside it: its colours as the list gave them, and its
 * corners as much smaller as the picture is. */
function Half({ of, side }: { of: Preview; side: "left" | "right" }) {
  const theme = {
    "--desk": of.desk,
    "--panel": of.panel,
    "--tile": of.tile,
    "--foreground": of.foreground,
    "--focus": of.focus,
    "--primary": of.primary,
    "--border": of.border,
    "--tile-radius": `${pictured(of.tile_radius, 12)}px`,
    "--control-radius": `${pictured(of.control_radius, 4)}px`,
  } as CSSProperties
  return (
    <span
      data-scheme={side}
      style={theme}
      className="relative flex-1 overflow-hidden bg-desk"
    >
      {side === "left" ? (
        <>
          <span className="absolute top-3 bottom-1.5 left-1.5 w-5 rounded-tile border border-border bg-panel" />
          <span className="absolute top-3 -right-5 bottom-1.5 left-8 rounded-tile border-2 border-focus bg-tile">
            <span className="absolute top-2 left-2 h-1 w-7 rounded-full bg-foreground opacity-80" />
            <span className="absolute top-4 left-2 h-1 w-4 rounded-full bg-foreground opacity-40" />
          </span>
        </>
      ) : (
        <span className="absolute top-3 right-1.5 bottom-1.5 -left-5 rounded-tile border border-border bg-tile">
          <span className="absolute right-2 bottom-2 h-2 w-5 rounded-control bg-primary" />
        </span>
      )}
    </span>
  )
}
