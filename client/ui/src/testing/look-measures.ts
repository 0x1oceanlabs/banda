/**
 * What is drawn with a gap, a height, a sign's size, a weight or a time
 * that is not of the set (ADR 0228, decision 3; `design.15`), by file,
 * once for each place: the look check holds this list both ways
 * (`client/web/src/look.test.ts`), and it only falls. A case that leaves its screen
 * leaves its line here. It is the work of step 4 of #5714.
 */

/** Cases that stand outside the set today, for one reason. */
export interface Outside {
  /** Why they stay, or the step that moves them. */
  why: string
  /** Each case as `file: what`, once for each place. */
  cases: string[]
}

// list: look-measures
export const MEASURES: Outside[] = [
  {
    why: "Stays: the Question's answer and its field are 36 px with one line, Roma's word of 2026-12-29. No measure of the set: a head of 36 would pass with it.",
    cases: [
      "apps/agents/pane/src/asking/QuestionForm.tsx: min-h-9",
      "client/ui/src/components/questionnaire.tsx: h-9",
      "client/ui/src/components/questionnaire.tsx: min-h-9",
    ],
  },
  {
    why: "Stays: parts of one drawing, not measures of the look: the dots of a Crew's strip and of a group's row, the empty places of the bar while it is edited, a Project's sign's letters, the arrow of the update's icon.",
    cases: [
      "apps/agents/pane/src/entries/crew.tsx: gap-0.75",
      "apps/agents/pane/src/entries/crew.tsx: gap-0.75",
      "apps/agents/pane/src/lines/subagents.tsx: gap-0.75",
      "client/ui/src/components/project-sign.tsx: font-bold",
      "client/ui/src/styles/globals.css: transition: transform 0.3s, opacity 0.2s",
      "client/web/src/next/bar/Bar.tsx: h-6.5",
      "client/web/src/next/bar/Bar.tsx: min-h-8.5",
      "client/web/src/next/bar/Bar.tsx: size-6.5",
      "client/web/src/settings/SignField.tsx: font-bold",
    ],
  },
  {
    why: "Step 4 of #5714: the Banda menu, which moves with its mock (#5856).",
    cases: [
      "client/web/src/menu/BandaMenu.tsx: gap-1.5",
      "client/web/src/menu/rows.tsx: min-h-7.5",
    ],
  },
  {
    why: "Step 4 of #5714: the kit's weights, with the screens a mock is drawn for.",
    cases: [
      "docs/design/kit/kit.css: font-weight: 550",
      "docs/design/kit/kit.css: font-weight: 700",
      "docs/design/kit/sub.css: font-weight: 450",
      "docs/design/kit/sub.css: font-weight: 550",
      "docs/design/kit/sub.css: font-weight: 550",
      "docs/design/kit/sub.css: font-weight: 700",
    ],
  },
]
