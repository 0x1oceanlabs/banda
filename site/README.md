# banda.so

Run `pnpm --filter @banda/site build` from the repository root. Astro renders
the pages into `site/dist/`. The second step, `publish.mjs`, reads those
files locally. It checks canonical paths, headings, links and reachability
before writing a Markdown version of each page, `llms.txt`, `robots.txt`
and `sitemap.xml`. These files appear in a production build and its preview.
The build makes no requests to an agent or a release server.

- Add each page under `src/pages/` and its title and description in
  `src/lib/site.ts`. Link it from a reachable page. The shared layout sets
  the canonical URL, JSON-LD, social tags and Markdown alternate.
- Keep guidance in the page markup. Use `data-no-md` on a simulated UI
  whose example text would distract an agent reading the guide.
  `src/lib/prompts.ts` feeds the dialog, the evaluation guide and `/ask.md`.
  Check the copied text against `/ask.md` and the guide. Keep the shared
  server page focused on requirements, account selection and access limits.
- Check the desktop and server requirements against the same Stable tag
  before updating `stable` in `src/lib/site.ts` and the date on
  `/for-agents/`. Downloads follow Latest independently.
- Keep the tested version and limits in each experiment when the guides
  move to a newer Stable. Check the receipt in its generated Markdown too.
- Keep the README’s `/#install` link and the older gallery anchors working.
  Try the navigation and install page with scripts disabled, then the
  homepage handoff with scripts enabled. Open the downloaded page offline
  and check that its name and theme survived.

Run `scripts/check.sh site` before a PR. Vercel builds from the repository
root under ADRs 0128, 0130 and 0133.
