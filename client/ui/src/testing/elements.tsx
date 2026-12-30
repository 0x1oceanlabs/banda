/**
 * Banda UI's elements on one page, for its picture alone
 * (`client/desktop/e2e/themes.spec.ts`): the real components in rows, each
 * as it stands, so a change to one shows beside the rest. No Banda draws
 * it: loaded, it draws itself over the window's page, whose styles and
 * theme it takes.
 */
import { Bell, Check, ChevronDown, Folder, Plus, Search } from "lucide-react"
import type { ReactNode } from "react"
import { createRoot } from "react-dom/client"
import { Alert, AlertDescription, AlertTitle } from "../components/alert"
import { Badge } from "../components/badge"
import { ArcOrb, BandaMark } from "../components/banda-mark"
import { Button } from "../components/button"
import { Checkbox } from "../components/checkbox"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "../components/dropdown-menu"
import { Input } from "../components/input"
import { Kbd } from "../components/kbd"
import { Progress } from "../components/progress"
import {
  Questionnaire,
  QuestionnaireChoice,
  QuestionnaireChoiceDescription,
  QuestionnaireChoices,
  QuestionnaireInput,
  QuestionnaireItem,
  QuestionnaireTitle,
} from "../components/questionnaire"
import { RadioGroup, RadioGroupItem } from "../components/radio-group"
import { Satellite } from "../components/satellite"
import { Segment, Segments } from "../components/segments"
import { Slider } from "../components/slider"
import { SURFACE } from "../components/surface"
import { Switch } from "../components/switch"
import { Tabs, TabsList, TabsTrigger } from "../components/tabs"
import { Textarea } from "../components/textarea"
import { MARK_WORDS, type MarkState } from "../lib/mark-state"
import { SATELLITE_WORDS, type SatelliteState } from "../lib/satellite"

const none = () => {}

function Row({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="text-meta text-muted-foreground">{name}</h2>
      <div className="flex flex-wrap items-center gap-3">{children}</div>
    </section>
  )
}

function Elements() {
  return (
    <main className="fixed inset-0 z-top grid grid-cols-2 gap-6 overflow-hidden bg-background p-6 text-ui text-foreground">
      <div className="flex flex-col gap-4">
        <Row name="Words">
          <span className="text-prose">Prose 14/22</span>
          <span className="text-ui">UI 14/20</span>
          <span className="text-ui font-medium">Head 500</span>
          <span className="font-mono text-code">Code 12/20</span>
          <span className="text-meta">Meta 12/16</span>
          <span className="text-figure">28</span>
        </Row>
        <Row name="Buttons">
          <Button>Primary</Button>
          <Button variant="outline">Outline</Button>
          <Button variant="secondary">Secondary</Button>
          <Button variant="ghost">Ghost</Button>
          <Button variant="destructive">Delete</Button>
          <Button variant="link">Link</Button>
          <Button disabled>Disabled</Button>
        </Row>
        <Row name="Sizes, a sign beside the words, a sign alone">
          <Button variant="outline">
            <Plus data-icon="inline-start" />
            Default
          </Button>
          <Button variant="outline" size="sm">
            <Plus data-icon="inline-start" />
            Small
          </Button>
          <Button variant="outline" size="xs">
            <Plus data-icon="inline-start" />
            Extra small
          </Button>
          <Button variant="outline" size="icon" aria-label="Add">
            <Plus />
          </Button>
          <Button variant="ghost" size="icon-sm" aria-label="Add">
            <Plus />
          </Button>
          <Button variant="ghost" size="icon-xs" aria-label="Add">
            <Plus />
          </Button>
          <Button variant="ghost" size="icon-row" aria-label="Add">
            <Plus />
          </Button>
          <Button variant="ghost" size="icon" aria-label="On" aria-pressed>
            <Bell />
          </Button>
        </Row>
        <Row name="Tags and keys">
          <Badge>Default</Badge>
          <Badge variant="secondary">Secondary</Badge>
          <Badge variant="destructive">Failed</Badge>
          <Badge variant="outline">Outline</Badge>
          <Badge variant="chip">
            <Folder />
            Chip
          </Badge>
          <Badge variant="quiet">Quiet</Badge>
          <Badge variant="pill">Pill</Badge>
          <Badge variant="tag">Tag</Badge>
          <Badge variant="count">3</Badge>
          <Kbd>⌘K</Kbd>
        </Row>
        <Row name="Fields">
          <Input className="w-48" placeholder="Empty" />
          <Input className="w-48" defaultValue="Filled" />
          <Input className="w-48" defaultValue="Wrong" aria-invalid />
          <Input className="w-48" defaultValue="Disabled" disabled />
          <Textarea className="w-48" defaultValue="More than a line" />
        </Row>
        <Row name="What is picked and set">
          <Checkbox aria-label="Off" />
          <Checkbox aria-label="On" defaultChecked />
          <Checkbox aria-label="Some" indeterminate />
          <RadioGroup defaultValue="b" className="flex w-fit gap-3">
            <RadioGroupItem value="a" aria-label="A" />
            <RadioGroupItem value="b" aria-label="B" />
          </RadioGroup>
          <Switch label="Off" on={false} onChange={none} />
          <Switch label="On" on onChange={none} />
          <div className="w-32">
            <Slider aria-label="How much" value={40} onChange={none} />
          </div>
          <Progress className="w-32" value={60} aria-label="How far" />
        </Row>
        <Row name="Tabs and segments">
          <Tabs defaultValue="one">
            <TabsList>
              <TabsTrigger value="one">Open</TabsTrigger>
              <TabsTrigger value="two">Second</TabsTrigger>
              <TabsTrigger value="three">Third</TabsTrigger>
            </TabsList>
          </Tabs>
          <Segments aria-label="Scheme">
            <Segment checked>Light</Segment>
            <Segment checked={false}>Dark</Segment>
            <Segment checked={false}>System</Segment>
          </Segments>
        </Row>
      </div>
      <div className="flex flex-col gap-4">
        <Row name="The Mark, the Arc and the satellites">
          {(Object.keys(MARK_WORDS) as MarkState[]).map((state) => (
            <BandaMark key={state} state={state} className="size-6" />
          ))}
          <ArcOrb className="size-6" />
          {(Object.keys(SATELLITE_WORDS) as SatelliteState[]).map((state) => (
            <Satellite key={state} state={state} size={12} />
          ))}
        </Row>
        <Row name="Corners and shadows">
          <span className="size-12 rounded-mark border" />
          <span className="size-12 rounded-small border" />
          <span className="size-12 rounded-control border" />
          <span className="size-12 rounded-card border" />
          <span className={`${SURFACE} size-12`} />
          <span className="size-12 rounded-card border bg-popover shadow-float" />
          <span className="size-12 rounded-card border bg-popover shadow-lift" />
          <span className="size-12 rounded-control bg-foreground/5" />
          <span className="size-12 rounded-control bg-foreground/8" />
        </Row>
        <Row name="A Question">
          <Questionnaire item="layout" shortcuts="numbers">
            <QuestionnaireItem name="layout">
              <QuestionnaireTitle>Which layout stays?</QuestionnaireTitle>
              <QuestionnaireChoices>
                <QuestionnaireChoice value="both" defaultChecked>
                  Keep both
                  <QuestionnaireChoiceDescription>
                    Nothing goes.
                  </QuestionnaireChoiceDescription>
                </QuestionnaireChoice>
                <QuestionnaireChoice value="new">
                  Drop the old one
                </QuestionnaireChoice>
                <QuestionnaireInput placeholder="In your own words" />
              </QuestionnaireChoices>
            </QuestionnaireItem>
          </Questionnaire>
        </Row>
        <Row name="A notice in the page">
          <Alert>
            <Check />
            <AlertTitle>Saved</AlertTitle>
            <AlertDescription>The machine keeps it.</AlertDescription>
          </Alert>
        </Row>
        <Row name="A menu">
          <DropdownMenu open modal={false}>
            <DropdownMenuTrigger render={<Button variant="outline" />}>
              Open
              <ChevronDown data-icon="inline-end" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-48">
              <DropdownMenuItem>
                <Search />
                Find
                <DropdownMenuShortcut>⌘F</DropdownMenuShortcut>
              </DropdownMenuItem>
              <DropdownMenuItem disabled>
                <Folder />
                Disabled
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem variant="destructive">Delete</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </Row>
      </div>
    </main>
  )
}

createRoot(document.body.appendChild(document.createElement("div"))).render(
  <Elements />
)
