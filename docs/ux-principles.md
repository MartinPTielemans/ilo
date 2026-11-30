# UX principles

[ux-spec.md](ux-spec.md) records Arc's measured values. This file records why they work, to guide calls Arc's recordings don't cover and surfaces Arc never had (such as agents).

Each principle gives what was **seen**, our **reading** of why, and how it **applies** to new work. When a measurement contradicts a principle, rewrite the principle.

## Everything has a place, and motion shows where

- **Seen.** The Library sits left of the first Space, and New Space past the last: two fingers past either end reach them. The Library pushes the page aside as one sheet as wide as what it holds while the sidebar shrinks toward the page underneath (`Motion › Library push, Library recede`). The Space delete dialog drops 32 pt into place and leaves back up; the Space form sinks as it leaves. Back, forward and reload stay in place while disabled, dimmed to white 0.26. Clicking the URL field opens the command bar over it; ⌘L opens the same bar centred where ⌘T's is. While the icon picker is open for an iconless Space, a dashed square holds the icon's slot with the name shifted aside and the picker's arrow pointing at it. The theme picker hangs beside the form, growing from and shrinking back into its arrow; from the Space menu, it sits arrowless over the page.
- **Reading.** Seeing where something came from tells you where to find it again. Spatial memory beats reading menus. A click has a place (the clicked control); a key has none, so it opens where keyboard surfaces always appear. Showing a result's slot while choosing makes the effect obvious without shifting anything else. A look's picker stays off what it colours.
- **Applies.** Give a new surface a place before giving it motion; it enters from that place and leaves the same way. Only pointer menus and popups appear from nowhere. Click-opened surfaces anchor to what was clicked; key-opened ones sit where ⌘T does. Pickers that create something reserve its slot while open. Background activity that persists across Spaces (media player, agent tasks) lives at the sidebar's foot, unaffected by Space switches, and leaves the foot once seen finished.

## Under the fingers, physics; otherwise, a fixed time

- **Seen.** When fingers lift, Space pages settle on a spring carrying gesture velocity (`Motion › Space settle`, ω ≈ 33). Dragging a theme handle, wave or dial updates the window every frame with zero lag. Sidebar reveal springs ~4 pt past rest. Key or click actions use fixed curves instead: ⌘S hides the sidebar in 110 ms; the delete dialog runs 275 ms ease-in-out. Fingers over Library cards scroll those cards directly.
- **Reading.** Dragged objects must preserve hand momentum or they stop feeling held. Keys and clicks impart no velocity, so short fixed curves are predictable.
- **Applies.** Gestures hand their velocity to a spring on release; keys and clicks use short fixed curves. One swipe moves one thing, however far fingers travel: one Space (never carrying on into the Library, per owner) or the list it starts in.

## One change at a time, in an order you can follow

- **Seen.** After Create, the Space form leaves bottom-up: buttons at 0 ms, field at 80 ms, title at 130 ms; the Space's rows appear only once the title is gone. Under the Library, the sidebar fades out by 0.48 of the travel while the Library moves with the page. After Delete, the Space switch waits until the dialog leaves (~0.33 s).
- **Reading.** Cause and effect stay legible: you see your action finish, then what changed.
- **Applies.** When an action changes something elsewhere (a switch, a list), let the acted-on surface finish leaving first. Stagger parts in reading/visual order.

## Readable at once, settled a moment later

- **Seen.** The delete dialog is opaque by 135 ms of its 275 ms travel. Rows reach within 0.75 pt of rest in 83–92 ms (`Motion › Row motion`). Clicking the Library fades the sidebar out in 33 ms.
- **Reading.** Motion explains; it never makes you wait. You can read and act before motion ends.
- **Applies.** Content is legible and accepts input within ~130 ms. Motion may finish after that, but must never block a key or click.

## A change shows that it happened

- **Seen.** Clicking Copy URL draws a check along its path; reload morphs to stop in 80 ms. One shape per action: ✕ closes, − unloads, trash removes (owner 2026-11-02, #1349). Clear shows no toast because the rows leaving show what happened. Close and Keep Pinned switches to the prior tab, scrolls to its row and rings it.
- **Reading.** A single-frame glyph swap is easy to miss, and a silent click gets clicked twice. Local motion confirms the action where the eye already is, with nothing to read. When the browser chooses what shows next, mark the choice in place.
- **Applies.** A glyph changing on the same control animates (`Motion › Glyph change`). A glyph differing because another tab or Space was selected appears immediately so switches stay instant.

## Wait for intent before acting

- **Seen.** Sidebar reveal waits ~100 ms at the edge, and after a fling waits until the pointer moves a few points (returning within 1 s from past the edge counts as moved). A swipe released short of halfway snaps back. The New Space pull creates a Space only if released once readied. Reordered rows stay put during a drag while a drop line marks the target. Link target expands long URLs only after 1.5 s of rest.
- **Reading.** Accidental triggers cost more than a brief wait or threshold. Rearranging a list mid-drag moves the target you're aiming at and forces constant re-reading.
- **Applies.** Edge hovers and gestures that open surfaces need a threshold and a felt ready state before committing. While dragging, preview the drop target in place and commit only on release.

## Quiet controls, loud thresholds

- **Seen.** Create Space doesn't react on hover or press; the delete dialog's destructive Delete darkens to 0.9 on hover while Cancel lightens by white 0.1, with 13 pt regular button labels and medium only on the question. New Space pull pops to 1.13×, glows and gives a trackpad click on ready and un-ready (Arc's other haptic is tab reorder; Space swipe has none). Clear shows an arrow only when it would also close the active tab. Command bar hover uses white 0.05 while selection keeps the accent; ↓/↑ move only selection. Row hover appears/disappears in 1 frame; only the selected row eases back from hover (~170 ms, `Motion › Row hover`). Icon picker shows trash only when an icon exists to remove.
- **Reading.** Reserve strong feedback for threshold crossings. Everyday controls stay calm while destructive ones react. A button marks a press that would reach further than it looks before it's pressed. Instant hover avoids trailing smears; easing back on the selected row reads as settling. Controls with nothing to act on (or a lone Space's header) are noise, and a delete with nothing to delete reads as a mistake. Back and forward are fixtures the hand goes to; the trash belongs to what's there, so it goes with it.
- **Applies.** Haptics, glows and overshoot are for thresholds. Every clickable button still signals interactivity quietly on hover (plate, fill, or tint shift, owner 2026-10-26) unless measured still. When a control's next press would take what's on screen, it says so before the press, quietly, on the control itself. Hover fills switch in 1 frame; only a persistent selected fill eases back. Hide contextual controls (including in menus) when there is nothing to act on; keep learned fixtures dimmed.

## Forgive rather than forbid

- **Seen.** Deleting a Space asks first, then archives its tabs instead of destroying them, and a toast offers ⌘Z. Clear asks nothing and ⌘Z restores the tabs; closed Today tabs go to the archive; Cancel on a new Space removes it and returns to the prior Space.
- **Reading.** Confirmations train people to click through. Undo lets people act fast and recover.
- **Applies.** Destructive actions use undo on the window's single ⌘Z stack (`ux-spec.md` › Undo, everywhere) and never prompt, however much goes at once (unlike Arc's Delete Space, ours doesn't ask; owner 2026-11-27). Private windows keep undo in memory only; quitting ends history. Confirm only what undo cannot recover: Clear History, deleting a profile, removing an extension, and deleting kept agent conversations.

## Teach the keys where they're used

- **Seen.** Dialog buttons carry `ESC` and `↩` chips; undo toasts name `⌘Z`; command bar rows and menus show shortcuts; Help's Essential Keyboard Shortcuts is five keys, not a reference wall.
- **Reading.** Shortcuts are learned at the moment they're useful, not from a manual.
- **Applies.** A button with a shortcut shows the shortcut on the button. An undoable toast names the undo key.

## A modifier changes where, not what

- **Seen.** `⌥↩` in the command bar opens the URL in a split pane; `⌥`-click on `+ New Tab` or links splits; `⌘`-click opens a background tab and `⇧⌘`-click foreground.
- **Reading.** The action stays familiar while the modifier picks the destination — one modifier to learn instead of new commands.
- **Applies.** Add a new destination via a modifier on an existing action, not a new command. `⌥` places the result beside the page. Modifiers mean the same across the command bar, sidebar and page.

## Delight on rare paths only

- **Seen.** Creating a Space has a flourish; switching, closing and clearing tabs have none. Pressing a row selects its tab and pressing a folder toggles it on mouse-down (100–300 ms sooner than mouse-up).
- **Reading.** What you do a hundred times a day must be instant; what you do once a month can have a moment.
- **Applies.** Put flourish only on rare paths. Hot paths stay plain and fast ([roadmap.md](roadmap.md#performance-gate)) and fire on mouse-down when a drag can carry the action. The command bar opens and closes in 1 frame — any motion stands between the user and their next keystroke. Skip Arc's 2 s Space-creation illustrations.

## Pay when it's looked at

- **Seen.** A tab opened in the background loads only when first shown, displaying its address and favicon until then.
- **Reading.** Opening ten links to read later must never slow the current page. Move cost to when the user looks while keeping the row informative.
- **Applies.** Defer work for unseen surfaces until viewed while marking their place. Run explicit user-initiated work (such as form submissions) immediately.

## Not known yet

Unrecorded Arc details; the calls in each PR stand until evidence changes them:

- Whether Arc's dialog and form colours follow the Space theme or stay fixed.
- Whether clicking outside the dialog cancels it.
- What Arc does under Reduce Motion.
- Whether Arc animates glyphs other than reload/stop, and how `−` turns back into `✕`.
- Where Arc shows pinned extensions, and whether only on hover.
- How Arc anchors permission prompts (ours hangs under the URL field, like Chrome).
- Where Arc's command bar opens when clicking the URL field inside a revealed hidden sidebar (ours opens centred as the reveal panel makes way).
- What Arc does when favorites exceed sidebar room (ours scroll with the list past 40% height).
