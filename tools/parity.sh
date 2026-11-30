#!/bin/bash
set -uo pipefail
[ $# -eq 2 ] || { echo "usage: $0 <preview> <output directory>" >&2; exit 2; }
preview=$(realpath "$1")
out=$(realpath -m "$2")
here=$(cd "$(dirname "$0")" && pwd)
face=$here/../app/assets/fonts/Inter-Regular.ttf
if command -v magick >/dev/null; then convert=(magick) montage=(magick montage); else convert=(convert) montage=(montage); fi

screens=(
  "sidebar|drawn at|"
  "sidebar-right|drawn at|PREVIEW_SIDEBAR_RIGHT=1"
  "library-right|library shown|PREVIEW_SIDEBAR_RIGHT=1 PREVIEW_LIBRARY=1"
  "library-spaces-right|library shown|PREVIEW_SIDEBAR_RIGHT=1 PREVIEW_LIBRARY=spaces"
  "command-bar|command bar drew|PREVIEW_BAR=tabs"
  "context-menu|menu drawn|PREVIEW_MENU=100,247"
  "site-controls|site controls settled|PREVIEW_SITE_CONTROLS=1"
  "icon-picker|icon picker drawn|PREVIEW_ICON_PICKER="
  "dialog|dialog settled|PREVIEW_DIALOG=1 PREVIEW_MENU=40,205,up,enter"
  "space-theme|drawn at|PREVIEW_THEME='x=0.5 y=0 colors=3'"
  "peek|link preview settled|PREVIEW_PEEK=1"
  "many-spaces|drawn at|PREVIEW_SPACES=16 PREVIEW_SIDEBAR=300"
  "many-spaces-library|library shown|PREVIEW_SPACES=8 PREVIEW_LIBRARY=spaces PREVIEW_SIZE=1100x700"
  "settings-least|settings held Sync|PREVIEW_ACCOUNT=signed-in PREVIEW_SIZE=720x480 PREVIEW_SCROLL=200"
  "translate-hover-dark|translate mark drawn|PREVIEW_TRANSLATE=es PREVIEW_APPEARANCE=dark|translate mark drawn at"
  "translate-hover-light|translate mark drawn|PREVIEW_TRANSLATE=es PREVIEW_APPEARANCE=light|translate mark drawn at"
  "foot-bar|foot bar drew|PREVIEW_FOOT_BAR=point"
  "model-menu-claude-dark|menu drawn|PREVIEW_MODEL_MENU=claude,sonnet PREVIEW_APPEARANCE=dark"
  "model-menu-claude-light|menu drawn|PREVIEW_MODEL_MENU=claude,sonnet PREVIEW_APPEARANCE=light"
  "model-menu-codex-dark|menu drawn|PREVIEW_MODEL_MENU=codex PREVIEW_APPEARANCE=dark"
  "model-menu-codex-light|menu drawn|PREVIEW_MODEL_MENU=codex PREVIEW_APPEARANCE=light"
  "safe-start-light|safe start card 0 at|PREVIEW_SAFE_START=1 PREVIEW_APPEARANCE=light"
  "safe-start-dark|safe start card 0 at|PREVIEW_SAFE_START=1 PREVIEW_APPEARANCE=dark"
  "safe-start-narrow|safe start card 0 at|PREVIEW_SAFE_START=unblocked PREVIEW_SIDEBAR=164"
  "app-menu-rest-light|drawn at|PREVIEW_APPEARANCE=light"
  "app-menu-rest-dark|drawn at|PREVIEW_APPEARANCE=dark"
  "app-menu-light|menu drawn|PREVIEW_APPEARANCE=light PREVIEW_CLICK=170,775"
  "app-menu-dark|menu drawn|PREVIEW_APPEARANCE=dark PREVIEW_CLICK=170,775"
  "live-folder-light|live folder 9000 answered|PREVIEW_LIVE_FOLDER=open PREVIEW_APPEARANCE=light"
  "live-folder-dark|live folder 9000 answered|PREVIEW_LIVE_FOLDER=open PREVIEW_APPEARANCE=dark"
  "live-folder-closed|live folder 9000 answered|PREVIEW_LIVE_FOLDER=closed"
  "live-folder-signed-out|live folder 9000 answered|PREVIEW_LIVE_FOLDER=signed-out"
  "live-folder-signed-out-dark|live folder 9000 answered|PREVIEW_LIVE_FOLDER=signed-out PREVIEW_APPEARANCE=dark"
  "live-folder-failed|live folder 9000 answered failed|PREVIEW_LIVE_FOLDER=failed"
  "live-folder-failed-dark|live folder 9000 answered failed|PREVIEW_LIVE_FOLDER=failed PREVIEW_APPEARANCE=dark"
  "live-folder-tooltip|tooltip drawn|PREVIEW_LIVE_FOLDER=failed PREVIEW_HOVER=90,386"
  "live-folder-space-menu|menu submenu Live .olders drawn|PREVIEW_LIVE_FOLDER=open PREVIEW_MENU=40,221,l,right"
  "live-folder-space-menu-dark|menu submenu Live .olders drawn|PREVIEW_LIVE_FOLDER=open PREVIEW_APPEARANCE=dark PREVIEW_MENU=40,221,l,right"
  "live-folder-menu|menu drawn|PREVIEW_LIVE_FOLDER=open PREVIEW_MENU=90,386"
  "live-folder-narrow|live folder 9000 answered|PREVIEW_LIVE_FOLDER=open PREVIEW_SIDEBAR=164"
  "live-folder-states-light|live folder 9000 answered|PREVIEW_LIVE_FOLDER=states PREVIEW_APPEARANCE=light"
  "live-folder-states-dark|live folder 9000 answered|PREVIEW_LIVE_FOLDER=states PREVIEW_APPEARANCE=dark"
  "live-folder-press|selected 9001|PREVIEW_LIVE_FOLDER=open PREVIEW_APPEARANCE=light PREVIEW_PRESS=100,553"
  "library-boards-light|library boards|PREVIEW_LIBRARY=boards PREVIEW_APPEARANCE=light"
  "library-boards-dark|library boards|PREVIEW_LIBRARY=boards PREVIEW_APPEARANCE=dark"
  "library-boards-menu|menu drawn|PREVIEW_LIBRARY=boards PREVIEW_MENU=180,111"
  "library-row-ring-light|library row ring at|PREVIEW_LIBRARY=boards PREVIEW_LIBRARY_ROW=2 PREVIEW_APPEARANCE=light"
  "library-row-ring-dark|library row ring at|PREVIEW_LIBRARY=boards PREVIEW_LIBRARY_ROW=2 PREVIEW_APPEARANCE=dark"
  "drm-note|drm note|PREVIEW_DRM=1"
  "new-tab-ring-light|sidebar ring 0 at|PREVIEW_EMPTY=new PREVIEW_FOCUS_SIDEBAR=1 PREVIEW_APPEARANCE=light"
  "new-tab-ring-dark|sidebar ring 0 at|PREVIEW_EMPTY=new PREVIEW_FOCUS_SIDEBAR=1 PREVIEW_APPEARANCE=dark"
  "session-working-light|drawn at|PREVIEW_TASKS=1 PREVIEW_SESSION=working PREVIEW_APPEARANCE=light"
  "session-working-dark|drawn at|PREVIEW_TASKS=1 PREVIEW_SESSION=working PREVIEW_APPEARANCE=dark"
  "session-done-light|drawn at|PREVIEW_TASKS=1 PREVIEW_SESSION=done PREVIEW_APPEARANCE=light"
  "session-done-dark|drawn at|PREVIEW_TASKS=1 PREVIEW_SESSION=done PREVIEW_APPEARANCE=dark"
  "session-open-light|drawn at|PREVIEW_TASKS=1 PREVIEW_SESSION=open PREVIEW_APPEARANCE=light"
  "session-open-dark|drawn at|PREVIEW_TASKS=1 PREVIEW_SESSION=open PREVIEW_APPEARANCE=dark"
  "command-line-off-light|settings ilo-command|PREVIEW_COMMAND_LINE=off PREVIEW_APPEARANCE=light"
  "command-line-off-dark|settings ilo-command|PREVIEW_COMMAND_LINE=off PREVIEW_APPEARANCE=dark"
  "onboarding-welcome-light|onboarding step 1 settled|PREVIEW_ONBOARDING=light PREVIEW_ONBOARDING_STEP=1 PREVIEW_APPEARANCE=light"
  "onboarding-welcome-dark|onboarding step 1 settled|PREVIEW_ONBOARDING=dark PREVIEW_ONBOARDING_STEP=1 PREVIEW_APPEARANCE=dark"
  "onboarding-color-light|onboarding step 4 settled|PREVIEW_ONBOARDING=light PREVIEW_ONBOARDING_STEP=4 PREVIEW_ONBOARDING_PICK=4 PREVIEW_APPEARANCE=light"
  "onboarding-color-dark|onboarding step 4 settled|PREVIEW_ONBOARDING=dark PREVIEW_ONBOARDING_STEP=4 PREVIEW_ONBOARDING_PICK=4 PREVIEW_APPEARANCE=dark"
  "command-line-on-light|settings ilo-command|PREVIEW_COMMAND_LINE=on PREVIEW_APPEARANCE=light"
  "command-line-on-dark|settings ilo-command|PREVIEW_COMMAND_LINE=on PREVIEW_APPEARANCE=dark"
  "command-line-unsearched-light|settings ilo-command|PREVIEW_COMMAND_LINE=unsearched PREVIEW_APPEARANCE=light"
  "command-line-unsearched-dark|settings ilo-command|PREVIEW_COMMAND_LINE=unsearched PREVIEW_APPEARANCE=dark"
  "command-line-off-narrow|settings ilo-command|PREVIEW_COMMAND_LINE=off PREVIEW_APPEARANCE=light PREVIEW_SETTINGS_WIDTH=720"
  "command-line-unsearched-narrow|settings ilo-command|PREVIEW_COMMAND_LINE=unsearched PREVIEW_APPEARANCE=light PREVIEW_SETTINGS_WIDTH=720"
  "command-line-flatpak-off-light|settings ilo-command|PREVIEW_COMMAND_LINE=flatpak-off PREVIEW_APPEARANCE=light"
  "command-line-flatpak-on-light|settings ilo-command|PREVIEW_COMMAND_LINE=flatpak-on PREVIEW_APPEARANCE=light"
  "command-line-flatpak-on-dark|settings ilo-command|PREVIEW_COMMAND_LINE=flatpak-on PREVIEW_APPEARANCE=dark"
  "command-line-flatpak-on-narrow|settings ilo-command|PREVIEW_COMMAND_LINE=flatpak-on PREVIEW_APPEARANCE=light PREVIEW_SETTINGS_WIDTH=720"
  "assistants-start-light|settings assistant rows|PREVIEW_ASSISTANTS=start PREVIEW_APPEARANCE=light"
  "assistants-start-dark|settings assistant rows|PREVIEW_ASSISTANTS=start PREVIEW_APPEARANCE=dark"
  "assistants-signed-in-light|settings assistant rows|PREVIEW_ASSISTANTS=signed-in PREVIEW_APPEARANCE=light"
  "assistants-signed-in-dark|settings assistant rows|PREVIEW_ASSISTANTS=signed-in PREVIEW_APPEARANCE=dark"
  "assistants-models-light|settings assistant rows|PREVIEW_ASSISTANTS=models PREVIEW_APPEARANCE=light"
  "assistants-models-dark|settings assistant rows|PREVIEW_ASSISTANTS=models PREVIEW_APPEARANCE=dark"
)
case $(uname -s) in
  MINGW* | MSYS*) systems=(windows) drag= ;;
  *)
    systems=(wayland x11)
    cargo build -q --release --manifest-path "$here/../app/check/drag/Cargo.toml" \
      --target-dir "$here/../app/target"
    drag=$here/../app/target/release/drag
    ;;
esac
capture() {
  local then=() point=()
  [ -z "${4:-}" ] || point=(-Point "$4")
  [ -z "${4:-}" ] || then=(--then "set -e; at=\$(grep -m1 '$4' \"\$LOG\" | awk '{ print \$(NF - 1), \$NF }')
    set -- \$at
    { sleep 0.5; echo \"move \$1 \$2\"; sleep 0.5; echo \"move \$((\$1 + 1)) \$2\"; sleep 3; } |
      '$drag' 1280x800 > /dev/null &
    sleep 2; grim -c '$2'; wait")
  case $1 in
    windows) timeout 90 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$here/window-capture.ps1" \
      "$2" "$3" "$preview" -Moving 400 "${point[@]}" ;;
    x11) timeout 90 "$here/headless.sh" --moving 400 "${then[@]}" --x11 "$2" "$3" "$preview" ;;
    *) timeout 90 "$here/headless.sh" --moving 400 "${then[@]}" "$2" "$3" "$preview" ;;
  esac
}
missing=()
tiles=()
for screen in "${screens[@]}"; do
  IFS='|' read -r name ready settings point <<<"$screen"
  for system in "${systems[@]}"; do
    mkdir -p "$out/$system"
    png=$out/$system/$name.png
    if ! (eval "export PREVIEW_SIZE=1280x800 $settings" && capture "$system" "$png" "$ready" "$point" >/dev/null); then
      missing+=("$system/$name")
      rm -f "$png"
      "${convert[@]}" -size 1280x800 xc:'#301010' -font "$face" -pointsize 28 -fill white \
        -gravity center -annotate +0+0 "no capture: see $system/$name.log" "$out/$system/$name.missing.png"
      png=$out/$system/$name.missing.png
    fi
    tiles+=(-label "$name, $system" "$png")
  done
done
if [ "${systems[0]}" = wayland ]; then
  frames=$out/wayland/live-folder-press-frames
  mkdir -p "$frames"
  # shellcheck disable=SC2016
  grab='set -e
    ms() { date +%s%3N; }
    ! grep -q "^browser: preview press$" "$LOG" || { echo "pressed before the first frame" >&2; exit 1; }
    start=$(ms) pressed= n=0
    while [ -z "$pressed" ] || [ $(($(ms) - pressed)) -lt 2000 ]; do
      [ $(($(ms) - start)) -lt 10000 ] || { echo "no press in 10 s" >&2; exit 1; }
      grim "$FRAMES/frame-$n.png"
      echo "$n $(ms)" >> "$FRAMES/times"
      n=$((n + 1))
      [ -n "$pressed" ] || ! grep -q "^browser: preview press$" "$LOG" || pressed=$(ms)
    done
    [ "$n" -gt 1 ] && [ "$(head -1 "$FRAMES/times" | cut -d" " -f2)" -lt "$pressed" ] ||
      { echo "no frame before the press" >&2; exit 1; }
    first=$(head -1 "$FRAMES/times" | cut -d" " -f2)
    while read -r i at; do
      mv "$FRAMES/frame-$i.png" "$FRAMES/$(printf %05d $((at - first))).png"
    done < "$FRAMES/times"
    echo $((pressed - first)) > "$FRAMES/press"
    rm "$FRAMES/times"'
  if ! (export PREVIEW_SIZE=1280x800 PREVIEW_LIVE_FOLDER=open PREVIEW_APPEARANCE=light \
    PREVIEW_PRESS=100,553,4000 FRAMES="$frames" &&
    timeout 90 "$here/headless.sh" --moving 400 --then "$grab" "$frames/start.png" \
      'live folder 9000 answered' "$preview" > "$out/wayland/live-folder-press-frames.log" 2>&1); then
    missing+=("wayland/live-folder-press-frames")
  fi
fi
"${montage[@]}" -font "$face" -pointsize 20 -fill white -background '#101010' -tile 2x \
  -geometry +12+12 "${tiles[@]}" "$out/sheet.png"
echo "$out/sheet.png"
for gap in "${missing[@]}"; do
  echo "No capture of $gap: its log is $out/$gap.log." >&2
  [ -z "${GITHUB_ACTIONS:-}" ] || echo "::warning title=Parity captures::No capture of $gap"
done
exit 0
