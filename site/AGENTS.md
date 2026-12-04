# wovenbrowser.com

MIT-licensed static website in `site/` (independent of root `AGENTS.md`). Run commands in `site/`: `vp install`, `vp dev`, `vp check`, `vp test`, `vp build`, `vp preview`.

## Principles

1. **Static HTML first.** Every page is prerendered HTML that reads in full before any script runs. Browser interactions live only in the single inline script `PAGE` (`src/page.ts`); `page` serializes its own source, so functions passed to it may use only their arguments and browser globals. CSS motion must include a `prefers-reduced-motion` still fallback; below-the-fold images load lazily.
2. **Native scrolling & interruptible motion.** No smooth-scroll libraries or scroll-jacking; clicks during animations act immediately.
3. **One goal per page & one shared shell.** Reuse `Shell` (`src/components/shell.tsx`), `TextPage`, and existing layout classes (`.top`, `.cols`, `.side`, `.text`, `.panel`, `.rows` in `src/styles.css`). Every new page must be reachable from the bar, footer, or a linked page.
4. **Show the real product & exact truth.** Real woven captures on public sites in throwaway profiles (update alt text on retakes). Every claim must match today's shipped download; never promise "free forever" ("free to use" only).

## Brand

- Lowercase `woven`, monochrome cord sheet (`--cord` `#F3F0E8`), ink type (`--ink` `#161618`), hairlines; colour comes from screenshots, never chrome; card backgrounds are flat colour, never pictures. Headings use Outfit (`public/fonts/outfit-500.woff2`), body uses system sans.
- An agent's task is a **thread** (user's own Claude/ChatGPT account; no built-in AI assistant). Never sell woven on speed or name competitor browsers.

## Non-obvious traps

- **Head imports**: everything a route imports outside its component loads with every page's head; keep heavy data (e.g. changelog) out of unrelated route heads.
- **Generated routes**: commit `src/routeTree.gen.ts` after `vp dev`/`vp build` or fresh clones fail typecheck.
- **Crawler & feeds**: files emitted by the build (like Atom feeds) need `prerender: { enabled: false }, sitemap: { exclude: true }` in `vite.config.ts`.
- **Summaries & legal sync**: update `public/llms.txt` when adding a page, platform, or requirement (and once the first non-draft blog post publishes). Keep `src/faq.ts` answers standalone (used as structured data). Update `/privacy` and `/terms` (and their footer dates) in the same PR as any change to what woven, sync, or the site sends/keeps.
- **Deploy compatibility**: publishing a browser release deploys `main`'s `site/` using the workflow at the release tag, so `main`'s `site/` must stay compatible with the latest tag's `extras.yml`. Until woven's first build ships, `STAND_IN` in `src/downloads.ts` routes download buttons to ilo 0.3.0.
- **Verification**: after shell or layout changes, run `tools/walk.mjs` in a VM or Linux runner and inspect captures.
