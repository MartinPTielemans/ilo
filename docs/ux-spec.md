# UX spec

Measured Arc 1.170 and Dia reference values, cross-cutting interaction and security constraints, unbuilt feature specs, and conflicts with Ardia. Arc's structure, behavior, layout and timings, with Dia's command bar and motion, are where every surface starts (the command bar itself opens instantly), and woven's look is its own (`app/design/tokens.toml`).

For shipped surfaces' exact tokens, copy and state machines, read `app/design/tokens.toml`, `app/src/` and `core/`. [ux-parity.md](ux-parity.md) tracks open parity items, and [ux-principles.md](ux-principles.md) explains why Arc's choices work.

## Attribution

Parts of this file and of `ux-parity.md` are adapted from Ardia (https://github.com/mantrakp04/ardia), from `docs/dia-spec.md` and `docs/dia-feature-parity.md`, with supporting values from `docs/omnibox-ux.md` and `apps/browser/src/lib/profileTheme.ts`. They are taken at tag `v0.2.40-nightly.5`, commit `fce3a02ffb917d2902af4ce47b398ce8b03a440d`. Copyright 2026 Mantra Patel. Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Changes from the originals: the material is reorganized by our features, Ardia's implementation is removed, and it is merged with our decisions and with Arc notes. The adapted parts keep their Apache-2.0 terms inside this GPL-3.0-or-later repository. Ardia's authors measured the values from Dia, a browser by The Browser Company. No Dia or Arc assets are included here.

## Reading this spec

**Precedence.**

1. Spaces and profiles stay separate above everything else: Spaces hold tabs, pinned tabs and colour; profiles hold cookies, history, logins and extensions. Where a Dia value says "profile", read "Space".
2. Structure, layout sizes and behavior come from Arc. Command bar and motion come from Dia (except the command bar opens and closes in one frame, and Arc-only surfaces keep Arc's motion). Materials, colours, radii, typography and icons are woven's own (`app/design/tokens.toml`). Dia's assistant surfaces (New Tab page, Chat) aren't copied.
3. Unmeasured Arc values fall back to Dia (*interim*) or [ux-principles.md](ux-principles.md) (#2177's remaining capture takes were closed not planned on 2026-11-28). Values marked **Ardia** are Ardia's choices, not measurements; treat as placeholders.

**Sources and units.** `D›X` is Ardia's `docs/dia-spec.md`, `P§n` its `docs/dia-feature-parity.md`, `O` `docs/omnibox-ux.md`. *bin* = binary/asset catalogs, *cap* = 2× screen capture, *rec* = 60–240 fps recording, **Arc (Ardia)** = Ardia's Arc recordings/binary, **Flecha** = flecha.dev v0.1.0 (MIT). Sizes are points; times are ms or s; springs are response and damping ratio ζ (mass 1, stiffness `(2π/response)²`, damping `4πζ/response`). SF Symbol names identify shapes only; never ship Arc's or Dia's assets or names.

## Motion

Measured curves and springs. Under the system's Reduce Motion (macOS Reduce Motion, Windows "Show animations in Windows" off, Linux GNOME animations off / KDE speed 0), nothing moves or scales and fades stay.

| Name | Value | Used for | Source |
|---|---|---|---|
| Row motion | spring 0.13 s / ζ 0.9 (within 0.75 pt of rest in 83–92 ms) | rows opening/closing room, closed row fade, new tab plate fade-in, Undo restore | Arc 1.170.0 rec 120 fps |
| Row hover | 1 frame in/out; only the selected row eases back from hover to selected over ~170 ms (`cubic-bezier(0, 0, 0.58, 1)`); keyboard shortcut clears hover until pointer moves | sidebar row and tile hover fill | Arc 1.170 rec 2× |
| Row press | plate shrinks to 0.99 (~1 pt each end) linearly over 70 ms; grows back on release | tab or folder row held; nav buttons back/forward/reload (`Nav press`: 30/32 over 70 ms, owner 2026-10-29) | Arc 1.170 rec 2× |
| Favorites room | critically damped, ω ≈ 25 rad/s (~240 ms) | favorite tiles making room during drag; row ↔ tile morph | Arc 1.170 rec 2× |
| Hover card in / out | in: opacity ease-out cubic 110 ms, scale 0.92 → 1 spring 0.25 s / ζ 0.75; out: opacity 110 ms, scale → 0.92 spring 0.2 s / ζ 0.6 | tab and favorite hover card | Dia bin (`D›Tab hover card motion`), owner #4413 |
| Split fold | `cubic-bezier(0.25, 0.1, 0.25, 1)`, 120 ms | split row segments trading widths on focus change | ours |
| Scroll edge | `cubic-bezier(0.25, 0.46, 0.45, 0.94)`, 250 ms | scroll edge lines fading in/out | Arc 1.17x, Dia 1.53.0 bin |
| List to a row | 0.22 s, `1 − (1 − t)^18` | list scrolling to a shown row | Arc 1.171 120 fps |
| Sidebar hide / show | hide: ease-out cubic 110 ms; show: ease-out cubic 100 ms | ⌘S toggling docked sidebar | Arc 1.170.0 rec 120 fps |
| Sidebar reveal in / out | in: ~100 ms edge wait, then spring 0.175 s / ζ 0.80 (~4 pt overshoot), no fade; out: spring 0.175 s / ζ 0.76 | hidden sidebar sliding out at window edge | Arc 1.170.0 rec 120 fps |
| Space settle | critically damped 0.19 s (ω ≈ 33 rad/s), carrying swipe velocity | Space swipe settle, switch slide, pull spring-back | Arc 1.170 rec 2× |
| Space colour | exponential τ ≈ 30 ms to neighbour; with Space settle on jumps; 1:1 on swipe | window tint cross-fade on Space switch | Arc 1.170 rec 2× |
| Library push / fade | push: spring 0.245 s / ζ 0.92; sidebar fade: out 33 ms, in 130 ms from 80 ms | Library pushing page card aside and closing | Arc 1.170.0 rec 120 fps, Arc 1.x video |
| Library recede | sidebar scale `1 − 0.076p` about `(sidebar edge + 128, mid y)`, opacity `1 − p/0.48`; Library sheet at `−width·(1 − p)` fading in as sidebar fades | sidebar receding under Library (gesture and click) | Arc 1.170 rec 2× |
| Library end | rubber band `80·(1 − 1/(0.25·x/80 + 1))` past open; springs back on Library push | overscrolling past open Library | Arc 1.170 rec, ours |
| New Space pull | ready: ring closes 60 ms, dot → + 70 ms, pop 1.13× and back 120 ms from 40 ms; un-ready: 120 ms; release: form at once, circle back 100 ms ease-in-out | pull past last Space | Arc 1.170 rec |
| Space form leave | bottom-up stagger, 150 ms each (`opacity 1 − t³`, sink `20t²` pt): buttons 0 ms (no sink), rows 40 ms, field 80 ms, title 130 ms | Create a Space form dismissing | Arc 1.170 rec 2× |
| Dialog | drop 32 pt over 275 ms ease-in-out (opaque at 135 ms); out reverses | delete / confirmation dialogs | Arc 1.170 rec 2× |
| Tooltip in / out | in: 1 frame; out: ease-out 270 ms | button, favorite and folder tooltips | Arc 1.170 rec 2× |
| Toast | in: scale from 0.7 about top-mid, spring 0.32 s / ζ 0.52 (1.04 peak), linear fade 100 ms; bump in place: 1.044× in 40 ms, back by 200 ms; out: → 0.7 + fade 70 ms ease-in | window top-right toast | Arc 1.170 rec 2×, Arc 1.171 RE |
| Icon picker | in: scale 0.05 → 1 about arrow tip over 110 ms ease-out cubic + fade; out: fade 110 ms; Emoji ↔ Icon tabs: 270 pt slide over 200 ms ease-out | Space / favorite icon picker | Arc 1.170 rec 2×, owner #4413 |
| Zoom HUD | in: scale 0.4 → 1 over 180 ms ease-out + 100 ms fade; change: dip to 0.45 in 85 ms ease-in-out, back 150 ms ease-out; out: → 0.4 + fade 70 ms ease-in | page zoom HUD | Arc 1.170 rec 2× |
| Folder open / close | open: ease-out `cubic-bezier(0, 0, 0.58, 1)` 200 ms; close: critically damped ω ≈ 25 rad/s (~240 ms) | folder rows expanding/collapsing | Arc 1.170 rec 2× |
| Status dot breath | cosine opacity 0.35 → 1 → 0.35, period 1.4 s (kept under Reduce Motion) | loading / working / waiting indicator loop | ours (#321, owner #4413) |
| Glyph change | old shrinks to 0.6 + fades over 70 ms linear; new grows from 0.8 over 80 ms + fades in over 40 ms | glyph changing on same control (reload/stop, mute, folder, check → link) | Arc 1.170 rec 2× |
| Check draw | stroke draws left → point → right, 250 ms ease-in-out | Copy URL confirmation check | Arc (owner), ours |
| Intro / onboarding | knot draws 0.9 s ease-in-out on 132 pt plate; at 1.0 s plate grows to 780 × 486 card over 0.55 s `cubic-bezier(0.3, 1, 0.3, 1)`; steps slide 32 pt over 200 ms ease-out; exit fades 200 ms | first launch onboarding (skippable by any key/click) | ours |
| Page elsewhere | step back to 0.8× over 200 ms ease-out cubic with black 0.12 veil; come back in 1 frame on press | tab currently live in another window | ours (#292) |

## Layout and interaction baselines

Measured Arc 1.170 and Dia geometry and timing constants (woven's visual look—neutral greys, HUD window material 13 with flat `space-tint` and no gradient/glow per #4402, radii, type and icons—lives in `app/design/tokens.toml`).

| Surface | Measured baseline | Source |
|---|---|---|
| Window & card | Card inset 10 pt on every side (docked or hidden); card radius 6 pt circular; traffic light centres `(20, 24), (43, 24), (66, 24)`; resize edge ~3 pt | Arc 1.170.0 ax, cap; Dia P§1 |
| Sidebar frame | Default width 228 pt (range 164–500; past min hides in 1 frame; double-click resets); header row centre 23.5, plates 32 × 32 (x 77 / 122 / 156 / 190 at 228); URL field 36 tall, 8 in, top 46 | Arc 1.170.0 ax, cap, rec |
| Favorites & rows | Favorite tile 47 tall, 8 gap, max 12 tiles, up to 4 columns (≥ 47 wide), scrolls with list past 40% sidebar height; row pitch 41, height 40, plate 36 (8 in); favicon 18 at x 17, title at x 43; nested folders indent 16/level; close ✕ 26 × 26 (5 in) | Arc 1.170.0 ax, cap; Arc 1.171 ax |
| Hover, tooltips & reveal | Hover card delay 0.5 s; button/favorite/folder tooltip delay 1.6 s (capsule 27 tall); closed-folder preview delay 0.45 s, 240 wide; reveal panel inset 5, hold zone 24 pt past panel; media player foot stack 33 tall → 65.5 on hover (100 ms delay, 200 ms ease-out) | Arc 1.170 rec; Arc 1.171; Dia bin |
| Spaces & swipe | Switcher footer 50 tall, band 42 in, items 36 × 34 at 34 pitch (min 22 for active when squeezed), 8 pt dot; swipe tracking `−0.5×` delta, rubber band `255·(1 − 1/(0.15·x/255 + 1))`, release `≥ 5 pt/s` (100 ms velocity history, ±1 Space); wheel sum `< 49 ms`, `> 1 pt` pages once, ignore 250 ms; New Space pull ≤ 41 pt (ready at 38) | Arc 1.170.0 cap, ax; Dia 1.50.1 bin |
| Pickers & Library | Space icon picker 273 × 273 (radius 20, 56 glyphs 8 × 7 on 31 pitch); theme picker 357 × 509 (HSL field 340, 1–3 handles at +180° / +150° / +210°); Library width 417 (Spaces section `216 + 264/Space`, capped at window − 56) | Arc 1.170.0 cap, rec |
| Command bar | 765 wide centred, top 169 above window middle; input 64 tall, 50-tall rows (5 shown, up to 15); compact bar over URL field 350 × 310 (input 50); opens and closes in 1 frame; stable row 0 (local only, remote appends), no inline completion during IME or after delete/paste/whitespace | Arc 1.170.0 cap, ax, rec; Chrome O |
| Split view | Max 3 panes, 10 pt gap, 2 pt focus ring + ~8 pt glow; min/max 50–200 pt (1/10 card floor), snap to even within 15 pt; Expand Current Split leaves other panes 220 pt; drag targets rest `198.5 × 333.5` (37.5 in) → grown `322 × 532` (30 in) → active `362 × 600` (leans 43% toward pointer), slide ~110 ms + grow ~120 ms, one nearest target at a time, page scales to ~0.92; drag ghost `209 × 109.5` | Arc 1.170.0 rec, live; Dia rec, P§6 |
| Overlays, toast, find, zoom | Child windows over the page (`AGENTS.md` › Over the page); anchored panel grid (Ardia placeholder): 16 inset, radius 12, 32-tall rows, 8 from card edges; Toast 46.5 tall, 8 in at focused pane top-right (5 s default, pauses on hover/focus/inactive); Find bar `300 × 32`, 10 in, 1 frame; Zoom HUD 41.5 tall, 8 in, 5 s; Link target expands full URL after 1.5 s hover | Arc 1.170.0 cap, rec; Arc help; Ardia |
| Mini Player & Downloads | Mini Player rest: 6 pt corners, 1 pt white 0.17 rim, ~125 ms appear; hover: black 0.35 scrim (200 ms), buttons `28 × 28` / `29 × 28` (12 in); throw: `> 350 pt/s` or `> 6 pt`, corner ±45°, 10 in, spring 0.9 s / ζ 0.9, 40 pt side catch; Downloads recent hover: 0.2 s delay, up to 4 items, 25 ms stagger; fly-in: 1.10 s parabola topping +90 pt | Dia 1.50.1 rec, 1.53.0 bin; Arc 1.17x RE; owner #2099 |

### Undo, everywhere

Cross-cutting rule (ours; Arc undoes only Clear and Delete Space, owner's call): ⌘Z / ⇧⌘Z undo and redo across the window's one 100-edit history covering tab close, Clear, move, pin/unpin, favorite, folder, split, rename, Space delete/reorder and archive actions. Edit menu names the step ("Undo Move to Space") and falls back to the page's undo when empty. Private windows keep undo in memory only; quitting ends history. Only irreversible actions ask before acting (Clear History, deleting a profile, removing an extension, clearing kept agent threads).

### Deliberate non-goals

Calls decided against Arc or Dia so they aren't re-added by accident:

- **No window drag strip over the top of pages** — web apps keep tabs and menus there (Docs, Figma, Gmail); drag regions stay the sidebar, header and card margins (*provisional: orchestrator's call, 2026-11-04, #669, for owner review*).
- **No launch shimmer** — launch is a hot path; show the final frame at once (*provisional: orchestrator's call, 2026-11-04, #669, for owner review; revisit only with launch numbers from the performance gate showing it costs nothing*).
- **No install-while-idle updates** — the user restarts when they choose, the same on every OS (owner 2026-11-02, #1416, #1418).
- **No per-window collapsed pinned tabs** — kept per Space in core (#1400).
- **No conflicting-shortcut warning toast** — second press within 1 s handles kept keys without nagging (owner 2026-11-01).
- **No Dia New Tab page or built-in assistant surfaces.**
- **No AppleScript `execute` JavaScript** — violates principle 3 (#704).
- **No Boosts cloud gallery or account** (principle 2); **no trusted YouTube exception** in uBlock Origin (owner 2026-10-29).
- **No websites reading Space theme data** (#684).

## Security and cross-cutting constraints

Non-obvious invariants and traps whose reasons aren't obvious from reading code alone:

- **Passwords & agent handoff.** Blink's reveal eye shows only a password the user typed into an empty field (never an autofilled or page-set one) and masks again on blur. Whenever a tab becomes an agent's (session start or user handback), the core blurs the page first so an agent's screenshot can never reveal a password the user typed.
- **Scripts (AppleScript, macOS).** Settings › Agents' "Let scripts control the browser" is off by default (#704) because macOS's Automation prompt grants access to the sending terminal app, which admits every process running under it — agents included. woven answers only its own dictionary (`app/platform/mac/woven.sdef`), never Chromium's, and never runs page JavaScript.
- **Agent request card sanitization (#3548).** Any state-changing agent request carries the agent's own plain-text sentence (≤ 500 chars; refused if missing/longer). Before display, strip direction overrides and invisible characters (keeping joiners/emoji selectors), normalize whitespace/control/blank glyphs to spaces, and collapse double quotes and runs of single quotes to one single mark so the agent cannot close its own quotes or impersonate browser-verified facts. In the raw inspector ("See the whole request"), escape control/invisible/direction/non-space whitespace characters as `\u{…}` on a darker plate and escape literal `\u{` as `\u{005C}u{` so unmarked escapes are always the browser's. Strip client names trying to impersonate woven or "the browser" to `MCP client`.
- **Agent action allowlist (`bc_agent_may_act`).** Agents get only page actions (back, click, close_tab, forward, hand_off, navigate, press_key, read_page, screenshot, scroll, select_option, snapshot, type). The core explicitly refuses `ad_blocking`, `devtools`, `passwords`, `profile_settings` and any unlisted action with a logged reason, without starting a session (principle 3).
- **Sync invariants.**
  - *Forward compatibility:* if a newer woven writes Spaces in a format or field this version cannot read in full, this device stops syncing Spaces (prompting an update) rather than overwriting unknown data, while continuing to sync everything else.
  - *Which computer shows a tab (#3470):* each computer keeps one record listing the Today tabs its windows show, written 2 minutes after the list changes and renewed at most once a day, only while someone is using the computer. Other computers don't auto-archive those tabs until the record drops them, that computer signs out (deleting its records) or leaves the account's device list, or 30 days pass from the record's own time; after a launch, a wake or a relay reconnect they archive nothing until they've downloaded the account's Spaces, or for 2 minutes if they can't. Its id (`shown:` and the computer's sync ID) is no UUID, so a version without it drops the record instead of stopping; a new field on a Space, pin or tab would stop every older computer and phone.
  - *Server blindness:* synced data is end-to-end encrypted with the account secret; the server knows a device only by its kind (e.g., "woven on Mac"), never by its name.
  - *First Space on a new device:* when initial sync brings the account's Spaces to a fresh device, the untouched default Space (no user name, icon, pinned tabs, folders or favorites — onboarding colour alone doesn't keep it) is replaced, moving its Today tabs to the top of the account's first Space so nothing open is lost.
- **Ad blocking.** Ships upstream uBlock Origin (not Helium's fork) because upstream releases are what users and list authors test. No site is trusted by default, including YouTube (owner 2026-10-29). Its housekeeping timers are patched (`app/fetch-ublock.sh`) to run once after work rather than re-arming, so they never wake an idle browser (principle 1). As a Manifest V2 extension, it relies on ungoogled-chromium's Manifest V2 patch.

## Keyboard and mouse

- **Focus and precedence.** Chrome's reserved commands reach woven before the page (New Tab, New Window, New Incognito Window, Close Tab, Close Window, Reopen Closed Tab, Next/Previous Tab, Quit); extensions can't take them. Other browser keys fire only if the page doesn't keep them, or on a second press within 1 s (repeats ignored on macOS), or when set to **Prefer woven** in Settings › Shortcuts. Where Arc and Dia clash, Arc's key wins (*2026-10-25, owner to confirm*).
- **Off the Mac (Linux and Windows).** Ctrl replaces ⌘ and Alt replaces ⌃, except ⌃Tab stays Ctrl+Tab (Alt+Tab is the desktop's). woven's bindings win over Chrome's on clashes (`Alt+1–9` Spaces, `Ctrl+1–9` tabs, `Ctrl+Shift+C` Copy URL, `Ctrl+S` toggle sidebar, `Ctrl+J` jump to selection, `Ctrl+Shift+J` downloads; Chrome's DevTools stays on `F12`/`Ctrl+Alt+I` and Save Page on `Ctrl+Shift+S`). Chrome's Alt navigation stays Chrome's (`Alt+←`/`Alt+→` back/forward, `Alt+D` URL, `Alt+F4` close), so ⌃D Developer Mode has no default key off macOS. Off the Mac a shortcut shows that keyboard's own keys: modifiers are the PC's (`Ctrl`, `Alt`, `Shift`, `Super`), never `⌘`, `⌥` or `⌃`; other keys use the symbol a PC keyboard prints where one exists (`↩`, `⇥`, `⌫`, arrows) and the word where the key is labelled with a word (`Esc`, `Del`, `Home`, `End`, `Page Up`, `Page Down`) (owner 2026-12-01).
- **Rebinding.** Every command is rebindable in Settings › Shortcuts (stored per profile, no agent path) except Quit (⌘Q), Undo (⌘Z), ⌃Tab switcher, system Hide/Minimize/Edit/full screen, and reserved commands stay reserved on their new keys.

| Action | Arc | Dia | woven |
|---|---|---|---|
| New tab / window / incognito / blank | ⌘T / ⌘N / ⇧⌘N / ⌃⌘N | ⌘T / ⌘N / ⇧⌘N / — | Arc's |
| Command bar on current URL | ⌘L | ⌘L | ⌘L |
| Close tab / window | ⌘W / ⇧⌘W | ⌘W / ⇧⌘W | ⌘W / ⇧⌘W (⌘W with no tab closes window) |
| Reopen closed tab / Clear Today | ⇧⌘T / ⇧⌘K | ⇧⌘T / ⇧⌘K | ⇧⌘T / ⇧⌘K |
| Pin tab / Back to pinned URL | ⌘D / none | — / ⌘↩ | ⌘D / ⌘↩ |
| Toggle sidebar / Library | ⌘S / ⇧⌘L | ⌘S / — | ⌘S / ⇧⌘L |
| Little woven / open in main window | ⌥⌘N / ⌘O | — | Arc's |
| Switch Space 1–9 / next / prev | ⌃1–⌃9 / ⌥⌘→ / ⌥⌘← | ⌃1–⌃9 | Arc's |
| Next / previous tab | ⌥⌘↓ / ⌥⌘↑, ⌘} / ⌘{ | ⇧⌘] / ⇧⌘[, ⌥⌘ arrows | Arc's |
| Select tab 1–8 / last | ⌘1–⌘8 / ⌘9 (pinned first) | ⌘1–⌘8 / ⌘9 (sidebar order) | Dia's (Settings switches for favorites & 9th tab) |
| Recent tabs switcher | ⌃Tab | ⌃Tab / ⌃⇧Tab | ⌃Tab / ⌃⇧Tab (switcher while ⌃ held, owner 2026-11-15) |
| Search tabs | none | ⇧⌘A | ⇧⌘A |
| Split: add / close / focus panes | ⌃+ / ⌃⇧- / ⌃⇧] [ (splits), ⌃⇧1–4 | ⌃⇧= / — / ⌃⇧] [ (panes), ⌃⇧1–4 | ⌃+ / ⌃⇧- / Dia's pane focus *interim* |
| New note / New Board | ⌃⇧N / ⌃⇧E (New Easel) | — | Arc's |
| Find / next / prev / jump | ⌘F / ⌘G / ⇧⌘G / ⌘J | same | same (⌘E / ⌥⌘F open) |
| Copy URL / Markdown / Quote | ⇧⌘C / ⌥⇧⌘C / ⌃⇧⌘C | ⇧⌘C / ⌥⇧⌘C / — | ⇧⌘C / ⌥⇧⌘C (Quote open) |
| Paste URL as new tab / Match style | ⌥⌘V / ⇧⌘V | — | Arc's |
| Downloads / Save / Print / Capture | ⇧⌘J / ⇧⌘S / ⌘P / ⇧⌘2 | ⇧⌘J / ⇧⌘S / ⌘P / — | Arc's |
| DevTools / Console / Inspect / Source | ⌥⌘I / ⌥⌘J / ⌥⌘C / ⌥⌘U | + F12 | same + F12 |
| Developer Mode | ⌃D | — | ⌃D (macOS only; unreserved) |
| Back / forward / reload / force / stop | ⌘[ / ⌘] / ⌘R / ⇧⌘R / ⌘. | + ⌘← / ⌘→ | same + Esc stop |
| Zoom actual / in / out | ⌘0 / ⌘+ / ⌘- | same | same + hidden ⌘= |
| History / Clear browsing data | ⌘Y / — | ⌘Y / ⇧⌘⌫ | ⌘Y / ⇧⌘⌫ (unreserved) |
| Full screen / Settings | ⌃⌘F / ⌘, | Globe-F / ⌘, | Globe-F + ⌃⌘F / ⌘, |

Note: Arc's ⌃Space (Reveal Current Tab) has no default key here because macOS reserves ⌃Space for IME input-source switching.

**Mouse modifiers.** ⌘-click / middle-click opens a background tab (and on back/forward/reload opens the target behind, loading when shown); ⇧⌘-click opens in foreground; ⇧-click opens Peek (owner 2026-11-02, #1370); ⌥-click opens a link in a split pane (owner 2026-10-30, over Chrome's download); ⌥⌘-click opens Little woven (owner 2026-10-29; split pane in private windows). On Linux, `Shift+Alt-click` mirrors every ⌥-click because Openbox and Xfce capture plain `Alt-click` (#2755). Double-click a tab row to rename it.

## Picked by the owner, beyond Arc and Dia

Features beyond Arc and Dia come in only when the owner picks them; this section lists each. Add them to a phase before building them.

- **Ad blocking** (shipped, Phase 3) — built-in upstream uBlock Origin on by default in every profile, behind `core/ad_block.h`, with no trusted sites and no agent path.
- **Environments** (unbuilt, from Flecha) — one project's origins (e.g., local, staging, production) configured in Settings. `⌥⌘E` (*interim*) switches the current page to the project's next origin keeping path/query/hash; command bar lists sibling origins; URL field badges the environment, with production in red; agents ask before acting on production origins (owner to confirm).

## Unbuilt specs

- **Boosts: scripts** (Phase 4, second slice after CSS/Zap/editor/Arrange) — runs user scripts in logged-in pages, so it needs its own security review. Any Boost script modified outside woven stays disabled until the user re-enables it in the browser, and agents get no path to read, write or enable Boosts (principle 3).
- **Measured in Dia, not on the roadmap** (add to a phase before building):
  - *Sidebar tab groups:* header with icon, name and chevron 8 after name at white 0.5; open/close ~150 ms.
  - *Two-finger swipe back/forward:* custom chevron overlay with haptic at threshold; follows System Settings › Swipe between pages; scrollable carousels keep the gesture.
  - *Not our structure:* Dia's top tab strip and card toolbar stay out.

## Where Ardia conflicts with our decisions

| Ardia or Dia | woven |
|---|---|
| Spaces merged into profiles (P§5, `D›Profile paging`) | Spaces and profiles are separate |
| Pinned tabs and favorites belong to the profile (P§2) | Pinned tabs belong to the Space; favorites scope is configurable (profile by default) |
| Arc import turns Arc Spaces into profiles (P§20) | Spaces stay Spaces |
| Default layout is Dia's top/card address bar (P§4) | Arc's sidebar layout |
| Dia/Chrome keys win clashes (⌘D moved to ⌥⇧⌘D, P§4) | Arc's keys win clashes (⌘D pins, ⌘S hides sidebar; *2026-10-25, owner to confirm*) |
| AppleScript `execute` runs page JS (P§23) | Forbidden by principle 3; woven's AppleScript covers windows/Spaces/tabs only (#704) |
| Extension state polled every 1.5 s; unused profiles every 15 s (P§15, P§5) | Event-driven only (principle 1) |
| 1.49 New Tab area light 30 fps display link (`D›Area light`) | Not built |
| AI assistant surfaces ("Ask anything…", Chat, ⌘E, Tidy) | Out of scope |
| "Peek" names the hidden sidebar sliding out | Peek is Arc's link preview; edge slide is the sidebar reveal |
| Ardia's panel grid, Little Arc sizes and 8 h update check | Placeholders until measured or replaced by woven's own call |
