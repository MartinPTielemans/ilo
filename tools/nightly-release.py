"""What a nightly may publish, and what it may delete after, from its appcast and the releases.

The feed release (woven-nightly, or a branch's woven-nightly-<name>) holds the appcast; each build
is a prerelease of its own, tagged v<version>-<track>.<build>, where the track is the feed's tag
without "woven-". tools/nightly-release.sh runs it, with RELEASES one JSON object a line,
{"tag": ..., "assets": [names]}:

  nightly-release.py check REPO FEED RELEASE APPCAST DIR RELEASES
      Fails unless RELEASE is a build of FEED's track and every file APPCAST points at is in DIR,
      for RELEASE, or in a release already published, so the appcast names no missing file.
  nightly-release.py prune REPO FEED APPCAST RELEASES
      Prints "release TAG" for each of the track's builds the appcast no longer points into, and
      "asset NAME" for each of FEED's files but appcast.xml it no longer points at.
"""

import json
import os
import re
import sys
import xml.etree.ElementTree as ET


def build_tag(feed):
    return re.compile(r"^v\d+\.\d+\.\d+-" + re.escape(feed.removeprefix("woven-")) + r"\.\d+$")


def pointed(repo, appcast):
    prefix = f"https://github.com/{repo}/releases/download/"
    files = set()
    for enclosure in ET.parse(appcast).iter("enclosure"):
        url = enclosure.get("url", "")
        tag, _, name = url.removeprefix(prefix).partition("/")
        if not url.startswith(prefix) or not tag or not name or "/" in name:
            sys.exit(f"{appcast} points outside {prefix}: {url}")
        files.add((tag, name))
    return files


def published(path):
    with open(path) as f:
        return {release["tag"]: set(release["assets"]) for release in map(json.loads, f) if release}


def check(repo, feed, release, appcast, folder, releases):
    if not re.fullmatch(r"woven-nightly(-[a-z0-9][a-z0-9.-]*)?", feed):
        sys.exit(f"{feed} isn't woven-nightly or woven-nightly-<name>")
    if not build_tag(feed).match(release):
        sys.exit(f"{release} isn't a build of {feed}, v<version>-{feed.removeprefix('woven-')}.<build>")
    have = published(releases)
    local = set(os.listdir(folder))
    missing = sorted(
        f"{tag}/{name}" for tag, name in pointed(repo, appcast)
        if not (tag == release and name in local) and name not in have.get(tag, ())
    )
    if missing:
        sys.exit(f"{appcast} points at files nothing publishes: {', '.join(missing)}")
    if not any(tag == release for tag, _ in pointed(repo, appcast)):
        sys.exit(f"{appcast} points at nothing in {release}")


def prune(repo, feed, appcast, releases):
    files = pointed(repo, appcast)
    tags = {tag for tag, _ in files}
    have = published(releases)
    match = build_tag(feed)
    for tag in sorted(have):
        if match.match(tag) and tag not in tags:
            print("release", tag)
    for name in sorted(have.get(feed, ())):
        if name != "appcast.xml" and (feed, name) not in files:
            print("asset", name)


if __name__ == "__main__":
    command, args = sys.argv[1], sys.argv[2:]
    if command == "check" and len(args) == 6:
        check(*args)
    elif command == "prune" and len(args) == 4:
        prune(*args)
    else:
        sys.exit(__doc__)
