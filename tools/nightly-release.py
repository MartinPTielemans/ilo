"""What a nightly may publish, and what it may delete after, from its appcast and the releases.

The feed release (woven-nightly, or a branch's woven-nightly-<name>) holds the appcast; each build
is a prerelease of its own, tagged v<version>-<track>.<build>, where the track is the feed's tag
without "woven-". tools/nightly-release.sh runs it, with RELEASES one JSON object a line,
{"tag": ..., "assets": [names]}:

  nightly-release.py check REPO FEED RELEASE APPCAST DIR RELEASES
      Prints the name of each of DIR's woven-* packages, the files RELEASE gets, and fails unless
      there are some, RELEASE is a build of FEED's track and every file APPCAST points at is one of
      them or in a release already published, so the appcast names no missing file.
  nightly-release.py prune REPO FEED APPCAST RELEASES
      Prints "release TAG" for each of the track's builds the appcast no longer points into, and
      "asset NAME" for each of FEED's files but appcast.xml it no longer points at.

Drafts aren't published: RELEASES leaves them out, and a release with no tag is skipped.
"""

import json
import os
import re
import sys
import xml.etree.ElementTree as ET


def build_tag(feed):
    if not re.fullmatch(r"woven-nightly(-[a-z0-9][a-z0-9.-]*)?", feed):
        sys.exit(f"{feed} isn't woven-nightly or woven-nightly-<name>")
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
        releases = [json.loads(line) for line in f if line.strip()]
    return {release["tag"]: set(release["assets"]) for release in releases if release.get("tag")}


def packages(folder):
    return sorted(
        name for name in os.listdir(folder)
        if name.startswith("woven-") and os.path.isfile(os.path.join(folder, name))
    )


def check(repo, feed, release, appcast, folder, releases):
    if not build_tag(feed).match(release):
        sys.exit(f"{release} isn't a build of {feed}, v<version>-{feed.removeprefix('woven-')}.<build>")
    local = packages(folder)
    if not local:
        sys.exit(f"{folder} has no woven-* packages for {release}")
    have = published(releases)
    missing = sorted(
        f"{tag}/{name}" for tag, name in pointed(repo, appcast)
        if not (tag == release and name in local) and name not in have.get(tag, ())
    )
    if missing:
        sys.exit(f"{appcast} points at files nothing publishes: {', '.join(missing)}")
    if not any(tag == release for tag, _ in pointed(repo, appcast)):
        sys.exit(f"{appcast} points at nothing in {release}")
    print(*local, sep="\n")


def prune(repo, feed, appcast, releases):
    match = build_tag(feed)
    files = pointed(repo, appcast)
    if not files:
        sys.exit(f"{appcast} points at nothing, so nothing is pruned")
    tags = {tag for tag, _ in files}
    have = published(releases)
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
