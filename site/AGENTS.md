# wovenbrowser.com

The website for woven, the open-source browser (called ilo until 2026), in `site/` of the
browser's repository. The repository's `AGENTS.md` is the browser's and doesn't apply here, nothing
here is built into the browser, and the site is MIT (`LICENSE`) where the browser is GPL. Run every
command below in `site/`.

The site is [TanStack Start](https://tanstack.com/start) (React) on
[Vite+](https://viteplus.dev/guide), whose `vp` CLI runs everything: `vp install`, `vp dev`,
`vp test`, `vp check` (Oxfmt, Oxlint and the type check; `--fix` formats), `vp build` and
`vp preview`. `vp build` prerenders every page, so `dist/client` is static files any host can
serve; only the card's live numbers need Cloudflare's Worker (`src/worker.ts`).

## What we never compromise on

1. **The site is as fast as the browser claims to be.** Every page is prerendered HTML that reads
   in full before any script runs; script only adds the interactions. Nothing renders on the
   client alone, no page loads a script of the framework's, and there are no web fonts it can do
   without and no third-party scripts: no analytics, trackers or chat widgets. Pictures below the
   first screen load lazily, and video is muted and loads only when it's on screen.
2. **Native scrolling.** No smooth-scroll libraries and no scroll-jacking. Everything that moves
   can be interrupted: a click during an animation acts at once.
3. **One goal per page.** The home page exists to get people to download woven. Every section
   leads there or one layer deeper, and nothing competes with the download button.
4. **One site, not nine pages.** Every page is the same shell (`src/components/shell.tsx`): the
   sheet with its bar, the foot that ends it (the download card over the peaks in text,
   `src/components/peaks.ts`, then the links) and the page's script. A page adds only what is its own,
   in the shapes the others already use (`.top`, `.cols`, `.side`, `.text`, `.panel`, `.rows` in
   `src/styles.css`; `TextPage` makes Help, Privacy and Terms), and something new on one page is
   reachable from the bar, the foot or a page that has it. A feature no other page leads to or
   follows from isn't finished.
5. **Show the real product.** Real captures of woven, never mockups passed off as the app, and
   never another browser's icons, fonts, images or names. The screens in `public/media/woven/`
   (all but the sky, peaks and valley) are captures of woven on public sites, in a throwaway
   profile, and their alt text says what each shows: a retake changes both. Sites' own icons
   (`src/sites.ts`, `public/media/sites/`) may name the sites a thread works on, unaltered.
6. **Every sentence is exactly true.** Each claim matches what the browser does today, in the
   build the download gives. Nothing is promised free forever; "free to use" is as far as it goes.

## Traps

- No page runs React in the browser. A component renders once, at build time, so state, effects
  and handlers in it never run. What a page does is in the one inline script the shell ends it
  with, `PAGE` (`src/page.ts`: the download for the visitor's computer, the foot's closing knot and the
  peaks drawn alive under it, `src/field.ts`, the index's mark, the changelog's fold, filter and clip view). `page` reaches the
  browser as its own source, so it and the functions handed to it use only their arguments and the
  browser. Motion that needs no script is CSS (the hero's rise, the scroll-driven reveals), each
  with a still for a visitor who asks for less motion.
- The knot is `src/components/knot.tsx`, its cord drawn once and masked where it passes under.
  Every knot on a page needs its own `id`, which its mask is named from, and `sign` draws it with
  dashes that animate (`await`). `public/favicon.svg` is the same knot in one file: every
  stroke it shows sits in a `<g>`, which its dark-scheme rule recolours.
- A route file's `component` loads with its page; its `head`, and everything the file imports
  outside the component, loads with every page's head. Data as large as the changelog is imported
  by components only.
- The build's crawler takes every link that starts with `/` as a page to render and list in the
  sitemap, `/help#part` as one of its own. Link to the page alone, and give a file the build writes
  an entry in `pages` in `vite.config.ts` that turns both off, as the feed has.
- The blog is one Markdown file a post in `src/blog` (`src/blog.ts` says what its head holds). A
  post with `draft: true` shows in `vp dev` alone, and until one is out the build makes no blog:
  no `/blog`, no `/blog.xml`, no link in the foot. The first post out adds the blog to
  `public/llms.txt`.
- `/changelog.xml` is an Atom feed the build writes from `src/changelog.ts` (`src/feed.ts`). A
  release's `date` reads "29 October 2026", and the build fails on any other shape. Releases from
  before the rename say ilo, as they shipped, and carry `name: "ilo"`: woven started its versions
  again at 0.1.0, so they're a group of their own under woven's, anchored `#ilo-0.3.0`.
- `src/routeTree.gen.ts` is written by the router plugin on every `vp dev` and `vp build`.
  Commit it, or a fresh clone fails the type check before its first build.
- Files in `public/` are served from the root, so they're referenced as `/media/…`.
- Every page's head comes from `pageHead` in `src/seo.ts`: its title, description, canonical
  address and link preview. A new page that skips it shows the home page's preview when shared, and
  link scrapers take only absolute URLs, so the share image is named with the site's origin.
  `vp build` writes `sitemap.xml` from the pages it prerenders.
- `public/llms.txt` is the site's summary for AI answer engines, written by hand: a new page, a new
  platform or a change in what woven needs goes there too. The answers in `src/faq.ts` reach search
  engines as structured data, so each has to stand alone and say no more than the site does.
- `/privacy` and `/terms` say what woven, its sync server and this site send, keep and ask of
  people. A change to any of those changes them in the same PR, with the date at their foot. Both
  stay at those paths, because Google's sign-in screen links to them, and the privacy page's
  "Signing in with Google" section keeps what's read and kept, the Limited Use statement and how to
  remove Google, or Google's brand check can fail.
- `src/changelog.ts` is the changelog. A release is its `changes`, one for each thing a reader
  would name: its `kind` (security, new, changed or fixed), its `area` (the part of woven, in a name
  an earlier release already uses where one fits), its `text`, `only` the platforms it's for when
  not all (the text then doesn't open with "On the Mac,"), and `clip`, a clip's name when one shows
  it (`tools/clip.sh` makes the clip's three files, which a test checks are there). The page, the
  feed, the home page's version line and each platform's page all read it.
- The changelog shows a release only once it's published: the deploy lists the versions of the
  published `v*` releases in `WOVEN_PUBLISHED`, or `none` before woven's first (falling back to
  `ILO_PUBLISHED` for tags built under the older `site.yml`), and `isOut` in `src/changelog.ts`
  reads it. ilo's releases are tagged `ilo-v*`, and a dated ilo entry always shows. Unset, as in
  the checks and `vp dev`, every dated release shows.
- The home page's open-source card shows the repository's stars and its contributors' faces
  (`src/github.ts`). The page is built with them as `tools/numbers.mjs` found them at the deploy
  (`site.yml`), or as committed in `src/github.json` when GitHub didn't answer, and the page
  script brings them up to date from `/github.json`. That and `/github/faces/<login>` are the
  site's one script, `src/worker.ts`, which asks GitHub at most every ten minutes with the
  Worker's `GH_TOKEN` secret (`wrangler secret put GH_TOKEN`, a read-only token; without it GitHub
  soon stops answering). Cloudflare serves every file without the script. The site never asks
  GitHub from a visitor's browser, and `vp dev` has no script, so there the card keeps its build's
  numbers.
- `tools/walk.mjs` walks every page in headless Chrome at a desk's width and a phone's, fails on
  what a reader would trip over and leaves pictures of each page. Run it in a check VM or on a
  Linux runner after a change to the shell or a page's layout, and look at the pictures.
- A change to `site/` runs the site's checks and nothing of the browser's
  (`.github/scripts/ci-changes.cjs`). On main it then deploys to Cloudflare
  (`.github/workflows/site.yml`, `wrangler.jsonc`), so main is what the site's domain serves.
  Publishing a release deploys too, with the workflow as it stood at the release's tag, so main's
  `site/` has to build under the last tag's `site.yml` as well as main's.
- The download buttons link to `releases/latest/download/<file>` in the browser repo, with each
  platform's fixed file name from `src/downloads.ts`. GitHub serves whichever release is marked
  Latest, so every other release there (the engine builds) has to be made with `--latest=false`,
  or the buttons 404. The file names are the browser's `release.yml`'s. Until woven's first build
  is out, `STAND_IN` in `src/downloads.ts` sends every button to ilo 0.3.0's release page instead,
  and a note under each says so; setting it to `undefined` when woven ships removes both.

## Brand

- The name is **woven**, lowercase everywhere, even at the start of a sentence. Its mark is the
  knot, one cord in three loops. An agent's work in it is a **thread**: the user's own assistant
  (Claude or ChatGPT) working in tabs of its own. Weaving words go in headings, sparingly.
- The look is a cord sheet (`--cord` `#F3F0E8`) with ink type (`--ink` `#161618`) and hairlines,
  from the bar to the foot. Colour comes from the pictures,
  never from the chrome, and a card's background is a colour, never a picture. Headings are Outfit
  (`public/fonts/outfit-500.woff2`, OFL); text is the system's face.
- woven is never sold on speed, never set against another browser by name, and has no AI
  assistant of its own: threads run on the user's own account.

## Commits and pull requests

- Commit only when asked, with `git commit -s`. The `Signed-off-by` line is the owner's DCO
  certification.
- Authorship is human only: no `Co-Authored-By` trailers and no "Generated with" lines.
- Conventional commit titles in plain language, describing the outcome.
- Never open a PR unless asked. The body follows the repository's
  `.github/pull_request_template.md`. A visual change carries before-and-after captures, and
  motion a short video.
