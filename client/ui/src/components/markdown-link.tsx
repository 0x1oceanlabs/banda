import {
  createContext,
  isValidElement,
  useContext,
  type ComponentProps,
  type MouseEvent,
  type ReactNode,
} from "react"
import { asUrl } from "../lib/as-url"
import { namesPlace } from "../lib/bare-refs"
import { linkPath } from "../lib/file-links"
import { linkHint, outsideClick } from "../lib/links"
import { HoverCard, HoverCardContent, HoverCardTrigger } from "./hover-card"
import { MarkdownFileLink, useAsked } from "./markdown-file"
import { stopFollowing } from "./message-scroller"

/** The host supplies navigation; Markdown knows neither modules nor Electron. */
type OpenLink = (url: string, external: boolean) => void
const Opener = createContext<OpenLink | null>(null)

/** What a link says under the pointer, where a host opens it its own way. */
type LinkTitle = (url: string) => string
const Titled = createContext<LinkTitle>(linkHint)

/** What a link shows under the pointer in place of its hint, where the
 * host has a card for it: a pull request's state (ADR 0154, decision 3). */
type LinkCard = (url: string) => ReactNode
const Carded = createContext<LinkCard | null>(null)

/** The address a bare reference names, as `#12` a pull request's, where
 * the host knows whose it is (ADR 0154, decision 1); null for a word that
 * names nothing. */
type RefAddress = (word: string) => Promise<string | null>
const Named = createContext<RefAddress | null>(null)

/** How long the pointer rests on a link before its card opens, in ms. */
const RESTS = 500

export function MarkdownLinks({
  open,
  hint = linkHint,
  card = null,
  named = null,
  children,
}: {
  open: OpenLink
  hint?: LinkTitle
  card?: LinkCard | null
  named?: RefAddress | null
  children: ReactNode
}) {
  return (
    <Opener value={open}>
      <Titled value={hint}>
        <Carded value={card}>
          <Named value={named}>{children}</Named>
        </Carded>
      </Titled>
    </Opener>
  )
}

/** Only absolute HTTP(S) destinations participate in Thread navigation. */
export function webLink(href: string | undefined): URL | null {
  if (!href || !/^https?:\/\//i.test(href)) return null
  return asUrl(href)
}

/** What marks a note's citation and its way back, and a bare reference
 * drawn as a link: its words, which say whose it is already. */
type NoteMarks = {
  "data-footnote-ref"?: boolean
  "data-footnote-backref"?: boolean
  "data-named"?: string
}

/** A bare reference in plain text (`proseFiles`): a link to what it
 * names once the host has said its address, else its words. It is asked
 * about once the Markdown is written, not as each letter streams in. */
export function MarkdownRef({ children }: { children?: ReactNode }) {
  const word = typeof children === "string" ? children : ""
  const address = useAsked(useContext(Named), word)
  if (!address) return children
  return (
    <MarkdownLink href={address} data-named={word}>
      {children}
    </MarkdownLink>
  )
}

/** The words `node` draws. */
function wordsOf(node: ReactNode): string {
  if (Array.isArray(node)) return node.map(wordsOf).join("")
  if (isValidElement<{ children?: ReactNode }>(node))
    return wordsOf(node.props.children)
  return typeof node === "string" || typeof node === "number" ? `${node}` : ""
}

export function MarkdownLink({
  href,
  children,
  title,
  id,
  "data-footnote-ref": note,
  "data-footnote-backref": back,
  "data-named": named,
}: ComponentProps<"a"> & NoteMarks) {
  const open = useContext(Opener)
  const hint = useContext(Titled)
  const carded = useContext(Carded)
  if (href?.startsWith("#"))
    return (
      <PlaceLink
        href={href}
        id={id}
        data-footnote-ref={note}
        data-footnote-backref={back}
      >
        {children}
      </PlaceLink>
    )
  const url = webLink(href)
  const file = !url && href ? linkPath(href) : null
  if (file)
    return (
      <MarkdownFileLink at={file} href={href!}>
        {children}
      </MarkdownFileLink>
    )
  const bare = typeof children === "string" && children === href
  // Where the words say it already, as `PR #63`, its site says nothing.
  const site =
    url && !bare && named === undefined && !namesPlace(wordsOf(children), url)
  const follow = (event: MouseEvent<HTMLAnchorElement>) => {
    if (!open || !url || !href) return
    event.preventDefault()
    open(href, outsideClick(event))
  }
  const card = url && open && href ? carded?.(href) : null
  const link = (
    <a
      href={href}
      target="_blank"
      rel="noopener noreferrer"
      data-streamdown="link"
      data-named={named}
      className="font-medium wrap-anywhere text-ring"
      // The card says the hint's words too, and the two would overlap.
      title={card ? undefined : url && open && href ? hint(href) : title}
      onClick={follow}
      onContextMenu={(event) => {
        // macOS emits contextmenu instead of click for Ctrl+click.
        if (event.ctrlKey) follow(event)
      }}
    >
      <span
        className={
          bare && url
            ? "inline-block max-w-[min(100%,32rem)] truncate align-bottom underline underline-offset-2"
            : "underline underline-offset-2"
        }
      >
        {children}
      </span>
      {site && (
        <span className="ml-1 text-meta font-normal text-muted-foreground select-none">
          ({url.host})
        </span>
      )}
    </a>
  )
  if (!card) return link
  return (
    <HoverCard>
      <HoverCardTrigger delay={RESTS} render={link} />
      <HoverCardContent align="start" className="grid w-80 gap-2">
        {card}
        {/* The hint's words in every state of the card: where it goes
            and what a click does. */}
        <p className="text-meta wrap-anywhere whitespace-pre-line text-muted-foreground">
          {hint(href!)}
        </p>
      </HoverCardContent>
    </HoverCard>
  )
}

/**
 * A link to a place in its own reply, as a footnote's citation and its way
 * back (ADR 0063, decision 1), which keep their marks for Copy. It scrolls the Thread there and lights the
 * place once; it never opens a window, nor scrolls what holds the Thread.
 * A citation tells its note when hovered or focused.
 */
function PlaceLink({
  href,
  id,
  children,
  ...marks
}: NoteMarks & {
  href: string
  id?: string
  children: ReactNode
}) {
  return (
    <a
      {...marks}
      href={href}
      id={id}
      data-place=""
      className="font-medium text-ring"
      onPointerEnter={tell}
      onFocus={tell}
      onClick={go}
    >
      {children}
    </a>
  )
}

/** Each reply's ids are its own (`Markdown`), so the place is the
 * document's one of that id. */
const placeOf = (link: HTMLAnchorElement) =>
  link.ownerDocument.getElementById(link.getAttribute("href")!.slice(1))

/** A citation's title is its note's words, without the way back. */
function tell({ currentTarget: link }: { currentTarget: HTMLAnchorElement }) {
  if (link.title || link.closest("section[data-footnotes]")) return
  const note = placeOf(link)?.cloneNode(true) as HTMLElement | undefined
  if (!note) return
  for (const back of note.querySelectorAll("a[data-place]")) back.remove()
  link.title = (note.textContent ?? "").replace(/\s+/g, " ").trim()
}

const still =
  typeof matchMedia === "function"
    ? matchMedia("(prefers-reduced-motion: reduce)")
    : undefined
const LIT = {
  backgroundColor: "color-mix(in oklab, var(--primary) 18%, transparent)",
  color: "var(--foreground)",
}

/** Scrolls the Thread so the place is in its middle, and lights it once.
 * Up, as a note's way back goes, the Person moved it there by hand: the
 * Thread stops following its end, else a reply at its end would take it
 * back. Down, a followed reply goes on being followed. */
function go(event: MouseEvent<HTMLAnchorElement>) {
  event.preventDefault()
  const place = placeOf(event.currentTarget)
  if (!place) return
  const view = place.closest("[data-slot=message-scroller-viewport]")
  if (
    view &&
    place.getBoundingClientRect().top < view.getBoundingClientRect().top
  )
    stopFollowing(place, true)
  place.scrollIntoView({
    block: "center",
    // Chromium's: only the Thread scrolls, never the Strip around it.
    container: "nearest",
    behavior: still?.matches ? "auto" : "smooth",
  } as ScrollIntoViewOptions)
  place.animate([LIT, { ...LIT, offset: 0.4 }, {}], {
    duration: 1200,
    easing: "ease-out",
  })
}
