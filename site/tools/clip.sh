#!/bin/sh
set -eu
src=${1:?usage: tools/clip.sh recording.mp4 NAME [STILL]}
name=${2:?usage: tools/clip.sh recording.mp4 NAME [STILL]}
out="$(cd "$(dirname "$0")/.." && pwd)/public/media/changelog"
mkdir -p "$out"
length=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$src")
still=${3:-$(echo "$length / 2" | bc -l)}

ffmpeg -v error -y -i "$src" -an -vf "scale=1280:-2:flags=lanczos,fps=60" \
  -c:v libx264 -profile:v high -preset veryslow -crf 30 -pix_fmt yuv420p -movflags +faststart \
  "$out/$name.mp4"
frame() {
  png=$(mktemp -d)/frame.png
  ffmpeg -v error -y -ss "$1" -i "$out/$name.mp4" -frames:v 1 "$png"
  cwebp -quiet -q 80 "$png" -o "$2"
  rm -r "$(dirname "$png")"
}
frame 0 "$out/$name.webp"
frame "$still" "$out/$name-still.webp"
ls -l "$out/$name.mp4" "$out/$name.webp" "$out/$name-still.webp"
