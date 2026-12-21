/**
 * Any icon of Lucide's, picked (#4878): the ones a place suggests, then
 * every one by Lucide's groups, in one feed, and a search over them all.
 * What a place keeps is the icon's name. It fits a popover's card, and
 * draws only the rows in view: the icons are read as it first shows.
 */
import { Icon, SearchIcon } from "lucide-react"
import { useEffect, useId, useMemo, useRef, useState } from "react"
import {
  findIcons,
  groupsOf,
  iconNamed,
  type Icons,
  loadIcons,
  moved,
  type Place,
  rowsOf,
} from "../lib/icons"
import { cn } from "../lib/utils"
import { InputGroup, InputGroupAddon, InputGroupInput } from "./input-group"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "./select"
import { VirtualList, type VirtualListHandle } from "./virtual-list"

const COLUMNS = 8
const ROW = 36
const SUGGESTED = "Suggested"
/** The room of the icons, or of what is said in their place: less in a low
 * window, so what is around them in the popover stays in it, which is
 * `--icons-around` tall. */
const ROOM =
  "h-72 max-h-[max(6rem,calc(var(--available-height)-var(--icons-around,11rem)))]"

const hasIt = (names: readonly string[]) =>
  `${names.join(", ")} ${names.length > 1 ? "have" : "has"} it`

export function IconPicker({
  value,
  suggested,
  taken,
  without,
  onPick,
  disabled = false,
  autoFocus = false,
  className,
}: {
  /** The icon picked now, by its name. */
  value: string | undefined
  /** The icons its place offers first, by their names. */
  suggested: readonly string[]
  /** Who has each icon already, by its name: it is grey, says so, and is
   * still free to take. */
  taken?: ReadonlyMap<string, readonly string[]>
  /** An icon its place cannot keep. */
  without?: string
  onPick: (icon: string) => void
  disabled?: boolean
  /** Whether the search has the keys as it opens. */
  autoFocus?: boolean
  className?: string
}) {
  const [icons, setIcons] = useState<Icons>()
  const [failed, setFailed] = useState(false)
  const [query, setQuery] = useState("")
  const asked = query.trim()
  const [place, setPlace] = useState<Place>()
  const [pointed, setPointed] = useState<string>()
  const [part, setPart] = useState(SUGGESTED)
  const list = useRef<VirtualListHandle>(null)
  const input = useRef<HTMLInputElement>(null)
  const id = useId()

  useEffect(() => {
    let here = true
    loadIcons().then(
      (all) => {
        if (!here) return
        setIcons({
          ...all,
          icons: all.icons.filter(([name]) => name !== without),
        })
      },
      () => here && setFailed(true)
    )
    return () => {
      here = false
    }
  }, [without])

  const feed = useMemo(
    () =>
      icons && [
        {
          title: SUGGESTED,
          icons: suggested
            .map((name) => iconNamed(icons, name))
            .filter((icon) => icon !== undefined),
        },
        ...groupsOf(icons),
      ],
    [icons, suggested]
  )
  const rows = useMemo(() => {
    if (!icons || !feed) return []
    return rowsOf(
      asked ? [{ title: "Found", icons: findIcons(icons, asked) }] : feed,
      COLUMNS
    )
  }, [icons, feed, asked])

  const at = (one: Place | undefined) => {
    const row = one && rows[one.row]
    return typeof row === "object" ? row[one!.column] : undefined
  }
  const picked = icons && iconNamed(icons, value)
  const said = icons && (iconNamed(icons, pointed) ?? at(place) ?? picked)
  const cell = (row: number, column: number) => `${id}-${row}-${column}`

  const search = (text: string) => {
    setQuery(text)
    setPlace(undefined)
    setPointed(undefined)
    setPart(SUGGESTED)
    list.current?.scrollTo(0, "start")
  }
  const onKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    // An input method's own, while it writes.
    if (event.nativeEvent.isComposing) return
    const { key } = event
    if (key === "Escape" && query) {
      // Its own: the next one closes what it is in.
      event.preventDefault()
      event.stopPropagation()
      search("")
      return
    }
    if (key === "Enter") {
      event.preventDefault()
      const icon = at(place ?? (asked ? { row: 1, column: 0 } : undefined))
      if (icon && !disabled) onPick(icon[0])
      return
    }
    const across = key === "ArrowLeft" || key === "ArrowRight"
    if (!across && key !== "ArrowDown" && key !== "ArrowUp") return
    // Until an icon is in hand, the caret's own.
    if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return
    if (!place && (across || key === "ArrowUp")) return
    event.preventDefault()
    // From the part the select says, or where the view stands in it.
    const top = list.current?.shown().first ?? 0
    const next = moved(rows, place, key, Math.max(top, rows.indexOf(part)))
    setPointed(undefined)
    setPlace(next)
    // Up to a part's first row, its title shows too.
    if (next) list.current?.scrollTo(next.row === 1 ? 0 : next.row)
  }

  return (
    <div
      data-slot="icon-picker"
      className={cn("flex min-w-0 flex-col gap-2", className)}
    >
      <InputGroup>
        <InputGroupAddon>
          <SearchIcon />
        </InputGroupAddon>
        <InputGroupInput
          ref={input}
          autoFocus={autoFocus}
          role="combobox"
          aria-expanded
          aria-controls={id}
          aria-activedescendant={place && cell(place.row, place.column)}
          aria-label="Search icons"
          placeholder={
            icons
              ? `Search ${icons.icons.length.toLocaleString("en")} icons`
              : "Search icons"
          }
          value={query}
          onChange={(event) => search(event.target.value)}
          onKeyDown={onKeyDown}
        />
        {feed && !asked && (
          <InputGroupAddon align="inline-end">
            <Select
              value={part}
              onValueChange={(title) => {
                if (title === null) return
                setPlace(undefined)
                setPart(title)
                list.current?.scrollTo(rows.indexOf(title), "start")
              }}
            >
              <SelectTrigger
                size="sm"
                aria-label="Group"
                className="max-w-32 border-0 px-1 text-meta dark:bg-transparent"
              >
                <SelectValue className="truncate" />
              </SelectTrigger>
              <SelectContent
                align="end"
                alignItemWithTrigger={false}
                className="max-h-[min(20rem,var(--available-height))] w-56"
              >
                {feed.map(({ title }) => (
                  <SelectItem key={title} value={title}>
                    {title}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </InputGroupAddon>
        )}
      </InputGroup>
      {failed ? (
        <p role="alert" className={cn(ROOM, "text-meta text-destructive")}>
          Lucide's icons did not load. Open this again to try once more.
        </p>
      ) : icons && rows.length === 0 ? (
        <p
          role="status"
          className={cn(ROOM, "text-meta text-muted-foreground")}
        >
          No icon for “{asked}”.
        </p>
      ) : (
        <VirtualList
          ref={list}
          id={id}
          role="listbox"
          aria-label="Icons"
          tabIndex={-1}
          className={ROOM}
          count={rows.length}
          rowHeight={ROW}
          onPointerLeave={() => setPointed(undefined)}
          onScroll={() => {
            // At a scale of the page's own, a scroll to a title may stop
            // a part of a pixel above it.
            const { first, last } = list.current!.shown(1)
            // What the keys had in hand, scrolled away, is so no more.
            setPointed(undefined)
            setPlace((was) =>
              was && was.row >= first && was.row <= last ? was : undefined
            )
            // The last part may be too short to come to the top.
            if (last === rows.length - 1 && rows.indexOf(part) >= first) return
            const title = rows
              .slice(0, first + 1)
              .findLast((row) => typeof row === "string")
            if (title && !asked) setPart(title)
          }}
          row={(index, style) => {
            const row = rows[index]
            if (row === undefined) return null
            if (typeof row === "string")
              return (
                <div
                  role="presentation"
                  style={style}
                  className="flex items-end pb-1 text-meta text-muted-foreground"
                >
                  {row}
                </div>
              )
            return (
              <div
                role="presentation"
                style={style}
                className="grid grid-cols-8 gap-0.5"
              >
                {row.map(([name, , , , node], column) => {
                  const inHand = place?.row === index && place.column === column
                  const has = taken?.get(name)
                  return (
                    <button
                      key={name}
                      id={cell(index, column)}
                      type="button"
                      role="option"
                      tabIndex={-1}
                      aria-label={has ? `${name}, ${hasIt(has)}` : name}
                      aria-selected={name === picked?.[0]}
                      aria-disabled={disabled}
                      // The keys stay in the search.
                      onMouseDown={(event) => event.preventDefault()}
                      // Moved over, and not come under the pointer by a
                      // scroll of the keys'.
                      onPointerMove={(event) => {
                        if (event.movementX || event.movementY) setPointed(name)
                      }}
                      onClick={() => {
                        if (disabled) return
                        // The click may come straight from the machine name.
                        // Commit it on blur and take the next arrow here.
                        input.current?.focus({ preventScroll: true })
                        setPlace({ row: index, column })
                        onPick(name)
                      }}
                      className={cn(
                        "my-0.5 flex items-center justify-center rounded-control text-muted-foreground outline-none hover:bg-accent hover:text-foreground",
                        has && name !== picked?.[0] && "opacity-40",
                        inHand && "bg-accent text-foreground",
                        name === picked?.[0] &&
                          "bg-accent text-foreground ring-1 ring-ring ring-inset"
                      )}
                    >
                      <Icon iconNode={node} size={18} aria-hidden />
                    </button>
                  )
                })}
              </div>
            )
          }}
        />
      )}
      <p className="flex h-4 gap-2 text-meta whitespace-nowrap">
        {said && (
          <>
            <span className="font-medium">{said[0]}</span>
            <span className="min-w-0 truncate text-muted-foreground">
              {taken?.has(said[0])
                ? hasIt(taken.get(said[0])!)
                : said[1].map((group) => icons!.groups[group]).join(", ")}
            </span>
          </>
        )}
      </p>
    </div>
  )
}
