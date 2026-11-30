# Roadmap

Each phase ends with a check. Work that depends on a phase waits for its check. Open parity rows live in [ux-parity.md](ux-parity.md); per-OS check coverage is reported by `tools/runs-per-os.py`.

## Phase 0: UX spec

Ardia's Dia spec and parity list, merged with Arc 1.170 captures (60–120 fps recordings, 2× screenshots, measured sizes and timings) into [ux-spec.md](ux-spec.md) and [ux-parity.md](ux-parity.md).

**Done when** every Phase 3 feature has a spec entry with numbers. **Partly met:** Arc 1.170's core surfaces are captured; remaining capture takes (#2177) were closed not planned on 2026-11-28, so unmeasured items follow [ux-principles.md](ux-principles.md) and Dia baselines.

## Phase 1: architecture spike

GPUI and a prebuilt Chromium in one Mac process, to settle the run loop, native page view, overlays over the page, focus, keyboard and IME. A no-go meant Chromium Views.

**Met, go:** `spikes/gpui-cef/` and `spikes/gpui-ardia/` at `91ddfe6` (decision 4).

## Phase 2: engine

ungoogled-chromium built as Chrome's framework from `engine/series`, with embedding hooks, Manifest V2 kept and the password manager on. Prebuilt engines download so UI work never waits on a build; CI compiles the core on Linux.

**Done when** a prebuilt framework downloads and links into the app. **Met:** `engine/fetch.sh` and Core on Linux (#2010).

## Phase 3: daily-driver MVP on Mac

Sidebar, Spaces (with the Agent Space kind in the data model), command bar, split view, archive, profiles, extensions (including install prompts and popups), ad blocking on from the first page, passwords and autofill, downloads, find in page, DevTools, import from Arc and Chrome, Sparkle updates, signing and notarization.

**Done when** the parity checklist's MVP items pass and the performance gate holds. **Partly met:** signed and notarized builds with Sparkle updates shipped from ilo 0.1.x through 0.3.0 (woven 0.1.0 is next). Remaining open MVP items are in [ux-parity.md](ux-parity.md) (#2178); the performance gate doesn't hold yet.

## Phase 4: polish, parity and agents

Peek, Little woven, link rules (Arc's Air Traffic Control), themes, Boosts, end-to-end encrypted sync (not iCloud-only), Widevine, passkeys, and Boards (#3073).

Agents (decision 8): built-in local MCP server, isolated Agent Spaces (#1080), unthrottled hidden tabs, engine-native page access, per-agent and per-site permissions with activity log, human handoff, and tasks asked from ⌘T using the user's own `claude` or `codex` CLI.

**Partly met.** Built: Peek, Little woven, link rules, themes, Boosts (CSS, Zap, visual editor, Arrange), passkeys, Mac WebKit FairPlay and Linux Widevine DRM, and the agents stack (#1481, #1750, #1858). Open: sync (#589, core and UI implemented, tracking issue still open), Chromium Widevine on Mac and Windows (#649), Boards (#3073), Boost scripts, and remaining rows in [ux-parity.md](ux-parity.md).

## Phase 5: Windows, then Linux

Per platform: platform layer, packaging, updater, signing. Linux runs on native Wayland and X11 (decision 3); on wlroots' XWayland, panels can't keep keyboard focus, so use native Wayland there (#1646).

**Done when** each platform passes the MVP parity checklist and the performance gate (on Linux, both native Wayland and X11). **Partly met:** both ship with updates, but Windows builds are unsigned (#2180), some per-OS check runs remain open (`tools/runs-per-os.py`, #2179), and the performance gate doesn't hold yet.

## Performance gate

Measured on every release against Chrome, Helium and Ardia, following the method in Ardia's `docs/perf/vs-browsers.md`.

**Not held.** `./check.sh perf` (#2142) measures only against Chrome on CI runners, not yet on every release (#456):

- Memory at 10 and 20 tabs is 12–62% over Chrome (#2138).
- A launch's first page waits ~2 s for uBlock Origin (#2139).
- Tab switch takes 15–20 ms.

| Metric | Target |
|---|---|
| Cold launch → window on screen | ≤ Chrome |
| Tab switch → shown | ≤ 16 ms (Chrome: 8 ms) |
| New tab → first paint | ≤ Chrome |
| Memory at 1, 10 and 20 tabs | ≤ Chrome |
| Idle CPU and wakeups, 20 tabs | ≤ Chrome |
