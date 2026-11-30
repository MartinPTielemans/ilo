windows_procs() {
  PATTERN="$1" powershell.exe -NoProfile -NonInteractive -Command '
    Get-CimInstance Win32_Process | Where-Object {
      ("$($_.ExecutablePath) $($_.CommandLine)" -replace "\\", "/") -match $env:PATTERN
    } | ForEach-Object { $_.ProcessId }' | tr -d '\r'
}
pgrep() {
  [ "$1" = -f ] || { echo "pgrep: only -f" >&2; return 2; }
  ids=$(windows_procs "$2")
  [ -n "$ids" ] && echo "$ids"
}
pkill() {
  force=
  case "$1" in -9 | -KILL) force=//F; shift ;; esac
  [ "$1" = -f ] || { echo "pkill: only -f" >&2; return 2; }
  ids=$(windows_procs "$2")
  [ -n "$ids" ] || return 1
  for id in $ids; do
    taskkill $force //PID "$id" > /dev/null 2>&1 || true
  done
}
export MSYS2_ENV_CONV_EXCL=BROWSER_URL
export MSYS2_ARG_CONV_EXCL="--ad-block-filters=;--ignore-certificate-errors-spki-list="
windows_browser() {
  exec "$app/chrome.exe" "--user-data-dir=$(cygpath -w "${BROWSER_PROFILE_DIR:-$profile_dir}")" \
    "$@" < <(cat)
}
windows_bridge() {
  exec "$1" "$2" < <(cat "$3") > >(cat > "$4")
}
to_bmp() {
  IN="$(cygpath -w "$1")" OUT="$(cygpath -w "$2")" powershell.exe -NoProfile -NonInteractive \
    -Command 'Add-Type -AssemblyName System.Drawing
      $image = [System.Drawing.Image]::FromFile($env:IN)
      $image.Save($env:OUT, [System.Drawing.Imaging.ImageFormat]::Bmp)
      $image.Dispose()'
}
windows_animations() {
  ON="$1" powershell.exe -NoProfile -NonInteractive -Command '
    Add-Type -Namespace Check -Name User32 -MemberDefinition @"
[DllImport("user32.dll")]
public static extern bool SystemParametersInfoW(
  uint action, uint param, System.IntPtr value, uint ini);
"@
    # SPI_SETCLIENTAREAANIMATION, its value the pointer itself, and SPIF_UPDATEINIFILE with
    # SPIF_SENDCHANGE, as Windows broadcasts WM_SETTINGCHANGE only once the profile has the value.
    if (-not [Check.User32]::SystemParametersInfoW(0x1043, 0, [System.IntPtr][int]$env:ON, 3)) {
      exit 1
    }'
}
screen_png() {
  LEFT=$1 TOP=$2 RIGHT=$3 BOTTOM=$4 OUT="$(cygpath -w "$5")" powershell.exe -NoProfile \
    -NonInteractive -Command 'Add-Type -AssemblyName System.Drawing
      Add-Type -Namespace Check -Name Dpi -MemberDefinition @"
[DllImport("user32.dll")]
public static extern bool SetProcessDPIAware();
"@
      # The screen'"'"'s own pixels, as the driver gives them, at any scale.
      [Check.Dpi]::SetProcessDPIAware() | Out-Null
      $width = [int]$env:RIGHT - [int]$env:LEFT
      $height = [int]$env:BOTTOM - [int]$env:TOP
      $image = New-Object System.Drawing.Bitmap $width, $height
      $graphics = [System.Drawing.Graphics]::FromImage($image)
      $graphics.CopyFromScreen([int]$env:LEFT, [int]$env:TOP, 0, 0, $image.Size)
      $graphics.Dispose()
      $image.Save($env:OUT, [System.Drawing.Imaging.ImageFormat]::Png)
      $image.Dispose()'
}
