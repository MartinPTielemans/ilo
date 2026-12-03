# woven

Open-source Arc-style browser: ungoogled-chromium (`engine/`, C++ core in `core/`), GPUI Rust UI (`app/`), Swift/WebKit iPhone app (`mobile/ios/`), static website (`site/`).

## Product invariants

1. **Speed is the product.** Meet `docs/roadmap.md`'s hot-path gate (tab switch, new tab, command bar, launch): no JS UI runtime, no off-screen page rendering, no idle polling timers, no avoidable per-tab work.
2. **Cannot be taken away.** GPL-3.0-or-later (`site/` is MIT). No license/entitlement checks, paid features, ads, or data selling; user-data services stay self-hostable.
3. **Agents get sessions, never secrets.** Agents act inside logged-in http(s) sessions and never read passwords, cookies, or autofill, and never execute arbitrary page JS. New agent capabilities ship with permission check, confirmation UI, and activity-log entry in the same change.
4. **Arc's feel, woven's look.** Arc's structure/behavior/timings (with Dia's command bar & motion, opening in 1 frame) are the baseline unless a change is strictly better and justified in its PR. Look (colour, material, radii, type, icons, shadows) is woven's own (`app/design/tokens.toml`); never import other browsers' assets or names. Follow `docs/ux-principles.md` for unmeasured surfaces. **Woven 2.0** (approved Blueprint direction) supersedes Arc/Dia parity where they differ: neutral Liquid Glass floating rail with page-aware auto-slimming, one 34 px cell grammar, One Field (`⌘T`/`⌘F`), global Agents with Co-Browse Split and amber handoff, Stage Overview, and 5-room Settings. Its PRs cite this direction instead of per-difference Arc justification; Arc timings still hold everywhere else.
5. **Privacy strict by default.** Crash reports (EU Sentry) and daily counts are opt-in; WebRTC uses `default_public_interface_only` (or relay behind proxy); web platform defaults stay strict.

## Glossary

- **Space** (tabs, pinned tabs, theme color) vs **profile** (cookies, history, logins, extensions; shared by multiple Spaces).
- **Agent**: external MCP client or user's own `claude`/`codex` CLI working in an **Agent Space** (never a built-in assistant). **Handoff**: pausing an agent tab for user sign-in, 2FA, or CAPTCHA.

## Owner-machine safety

- Never send synthetic keys/clicks outside the app: use `BROWSER_DRIVE=1` stdin commands (`app/platform/mac/drive.mm`), or confirm our app is frontmost right before each event.
- Never run plain `screencapture` over the desktop: use `tools/window-screenshot.sh <pid> out.png` or `tools/window-record.sh <pid> <seconds> out.mp4`.
- Open dev/preview windows off the owner's main monitor: `BROWSER_DISPLAY=builtin` on Mac, or `HEADLESS_STAGE_DISPLAY=<id>` for a virtual display (fails closed), `tools/headless.sh` on Linux.
- Test with throwaway profiles (`~/Library/Caches/browser-app`); never touch real Chrome/Arc profiles or logged-in accounts without sign-off.
- Ask before starting a fresh Chromium checkout, major bump, or GN args change. Build via `engine/build.sh` (never plain `ninja`, which can OOM/panic the Mac). Read `engine/README.md` before changing pins or patches.
- Never edit `app/.deps/` in place (shared read-only cache); use `ILO_SETUP_LOCAL=1 ./setup.sh` and regenerate patches.
- Never create folders in `~/Projects`; scratch/downloads go in gitignored `.deps/` or `~/.cache`.
- Never run `lldb` (triggers auth prompt); diagnose hangs with `sample <pid>`, crashes with `~/Library/Logs/DiagnosticReports` (`___forwarding___` = freed ObjC object).

## Cross-surface checklist

Walk before calling work done:
- **UI & agents**: one core API; agent paths need permission rule + activity log.
- **Keyboard focus**: test with focus in both the page and GPUI (`tab_key_before_page` / `tab_key_unhandled`).
- **Overlays over pages**: child windows (`AddOver`); close on outside click before dispatch, reclaim keyboard if Chromium steals focus on commit, draw before showing, start motion on first visible frame (`window.is_visible()`).
- **Text input & window states**: Japanese IME (GPUI + pages), resize, fullscreen.
- **Profiles vs Spaces**: logins/cookies/extensions/sensitive-site lists belong to the profile; tabs belong to the Space.
- **Platforms**: keep per-OS code in `app/platform/` / `core/platform/`; verify `engine/check-linux.sh` for core changes.
- **Hot paths & docs**: include before/after gate timings for hot-path changes; update `site/` or `README.md` when user-visible behavior changes.
- **Reverse states**: every way in needs a way out and a way to inspect it.

## Dev, verify, and taste

- `app/`: `./setup.sh` (`./setup.sh ui` for UI-only, `./setup.sh dev` for dev engine), `cargo test --profile fast --lib` (`--release` before push), `./build.sh`, `./check.sh [runs...]`, `cargo run --profile fast --bin preview`, `BROWSER_CHECK=1`. Stop every spawned process (`pgrep -fl Browser.app` empty). Report skipped driven checks when app cannot activate.
- Resize captures (`sips -Z 1000`) before inspecting. Run `python3 -I tools/check-lints.py`.
- Taste: simple systems, smallest unsurprising model, zero speculative complexity; put the why in the commit message.
- Commit (`git commit -s`, conventional title, human authorship only) and open PRs only when asked; one issue per scoped worktree from `origin/main`; keep scratch notes out of the repo. If a rule conflicts with the task, ask before breaking it.
