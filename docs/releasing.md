# Releasing

woven has two tracks, both built by `.github/workflows/release.yml` on GitHub's hosted runners:

- **Releases** are built from an annotated tag, `v<version>`, read from `app/branding/update-feed` (release `woven-updates`' `appcast.xml`).
- **Nightlies** are built from `main` every 6 hours (00:00, 06:00, 12:00 and 18:00 UTC) when it has changed, read from release `woven-nightly`'s `appcast.xml` by copies with **Get nightly builds** enabled (Settings › About).

Both count builds by `git rev-list --count` of the commit, and updaters install only a higher build number. `main` is always ahead of a release branch, so a nightly copy turned off keeps its build until the next minor release cut from `main` passes it. Nothing ever downgrades.

## Release branches

Each minor release has a branch `release/<major>.<minor>`, and `main` carries the next minor:

- **Fixes** merge to `main` first, then cherry-pick to the release branch with `git cherry-pick -x`.
- **Patch versions** bump `app/Cargo.toml`, `app/Cargo.lock` and the release line in `app/platform/linux/flatpak/app.woven.browser.metainfo.xml` in a dedicated commit on the release branch.
- **Chromium security point releases** on the branch's major cherry-pick their pin commit the same way.
- **New minors** cut from `main`; their `release/<major>.<minor>` branch is cut from the `.0` tag when the first fix needs one.

## Cutting a release

A release's core batch lands first as one signed squash PR from `batch/<version>` (or `batch/<version>-<N>` when replayed), which the agent context budget accepts without the label because its folded PRs already passed (#2203). From that squash until the release branch is cut at its version commit, `main` accepts only checks, CI, docs and orchestrator-named release fixes.

1. **Bump the version** on the release's branch or on `main` (`app/Cargo.toml`, `app/Cargo.lock`, Flatpak metainfo) before the gate runs, so the gate proves the exact commit being tagged. New minors (and releases cut straight from `main`, such as 0.2.x and 0.3.0) tag from `main`; when a batch lands on the previous version, the tag can go on a version-only child commit of the gated commit.
2. **Ensure prebuilt engines exist for that commit** (every OS job stops without a matching engine):
   - Dispatch `engine-linux.yml` and `engine-windows-cross.yml` on `main` or `--ref release/<major>.<minor>`, and wait for `engine-linux-<commit>` and `engine-windows-<commit>`.
   - On a release branch, build the Mac engine on the owner's MacBook with `engine/build.sh`, then `tools/mac-engine-publish.sh` (`tools/mac-nightly.sh` builds `main` only).
3. **Verify the gate on the tagged commit:**
   - Check on Windows, Check on Linux and Check on macOS default runs must pass outside `app/check/quarantine.<os>` (quarantined items expire after 14 days or when their issue closes; `app/check/quarantine.sh`).
   - `VM_RUNS` in `.github/workflows/check-mac.yml` must pass on the owner's check VM (#2205).
   - Never waive an unquarantined failure at the gate.
4. **Add the changelog entry** in `site/src/changelog.ts` (`site/AGENTS.md`) and merge before tagging. It stays hidden on wovenbrowser.com until the GitHub release is published (`.github/workflows/site.yml`). Update notes open `/changelog#<version>` (`tools/appcast.sh`).
5. **Tag and push:**

   ```bash
   git tag -a --cleanup=verbatim -F notes.md v<version> <commit>
   git push origin v<version>
   ```

   - `--cleanup=verbatim` preserves `##` Markdown headings that git's default cleanup strips as comments.
   - Omit a top title line (GitHub shows the release name above) and contributor lists (added automatically to the GitHub draft). Include user-facing quarantined gaps under Known gaps, not check flakes.
   - Lightweight tags fail the workflow. Dispatching `release.yml` by hand before tagging runs a full dry run without creating a release, uploading symbols or staging Flatpak builds.
6. **Inspect and publish the draft release.** Always publish a draft before building the next: Linux builds don't follow an unpublished draft.
7. **Open a PR** to [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) with the manifests from the run's `winget` artifact.

## The nightly

`release.yml` runs every 6 hours (or on demand via `gh workflow run release.yml --ref main -f tag=woven-nightly`, e.g., after a Chromium security point release).

- **Commit selection** (`tools/nightly-commit.sh`): newest commit on `main` matching the Mac engine `engine/fetch.sh` fetches. Windows joins if its engine matches, otherwise keeps its previous build. Commits touching only `mobile/` or already on the feed build nothing. Because the appcast is signed beside the Mac build, a stale Mac engine skips the night.
- **Outputs:** signed/notarized Mac DMG + deltas from the previous three nightlies, Windows `-setup.exe` (no MSIX/winget), and a check-only Flatpak bundle. Marked `APP_TRACK=nightly`.
- **Layout** (`tools/nightly-release.sh`): each build is its own prerelease (`--latest=false`), tagged `v<version>-nightly.<build>` on the commit it was built from and titled `woven <version> nightly <build> (<commit>)`, holding that build's DMG, deltas and installer. Release `woven-nightly` is the feed's fixed home and holds only `appcast.xml`, whose entries point into the builds' releases and keep each OS's newest three builds. The appcast goes up only once every file it names is published; after it, the builds and `woven-nightly` files it no longer names are deleted, tags included, so an updater is never pointed at a removed file. Builds from before this layout stay in `woven-nightly` until they age out the same way. The tag pattern stays clear of `v<version>` (`release.yml` ignores `v*-nightly*` tags and releases) and of branch trials.
- **Turning off / on:** remove `app/branding/update-feed-nightly` from `main` to disable nightlies; restore it pointing at the repository's `woven-nightly/appcast.xml` release URL to re-enable.
- **Testing from a branch:** `gh workflow run release.yml --ref <branch> -f tag=woven-nightly-<name>` publishes the feed `woven-nightly-<name>` and builds `v<version>-nightly-<name>.<build>`, and prunes only those (no feed file needed; delete the releases and tags when done). `-f tag=woven-nightly` runs on `main` only.
- **Failure tracking:** opens or comments on the single issue "Release fails on main", closed by the next passing night (`.github/scripts/main-check.sh`).

## Release outputs and post-publish jobs

Draft release files keep stable names so `releases/latest/download/<name>` always points to the latest:

- `woven-mac-arm64.dmg` (signed and notarized) and `woven-mac-arm64-<a>-to-<b>.delta` (Sparkle deltas from the previous three Mac releases)
- `woven-windows-x64.msix` (unsigned; Store signs it) and `woven-windows-x64-setup.exe` (unsigned, for winget and direct downloads)
- `woven-linux-x86_64.flatpak` and `woven.flatpakref`
- `SHA256SUMS` and `appcast.xml`

Publishing the draft triggers:

- `publish`: copies `appcast.xml` to release `woven-updates` (`app/branding/update-feed`) and makes the staged Linux Flatpak live.
- `site`: deploys [wovenbrowser.com](https://wovenbrowser.com) using `site.yml` as it stood at the tag on `main`'s `site/` (trap: `main`'s `site/` must stay compatible with the latest tag's `site.yml` until the next tag). Prereleases don't deploy.
- `announce`: notifies the announcement bot via webhook (or it picks up the release at 10:00, 16:00, 21:00 Copenhagen time). Releases never wait on it.

Every non-release GitHub release (`woven-updates`, `woven-nightly`, each nightly's `v<version>-nightly.<build>`, and `engine-*` in [ilo-engine](https://github.com/MartinPTielemans/ilo-engine)) must use `--latest=false` so download links never point at them.

## Secrets and variables

**Mac.** Required to build the DMG (without all of them, no unsigned DMG is uploaded):

| Secret | Purpose |
|---|---|
| `MAC_CERTIFICATE_P12` | Developer ID Application certificate + key, base64 `.p12` |
| `MAC_CERTIFICATE_PASSWORD` | `.p12` password |
| `MAC_NOTARY_KEY` | App Store Connect API key, base64 `.p8` |
| `MAC_NOTARY_KEY_ID`, `MAC_NOTARY_ISSUER_ID` | Notary key ID and issuer ID |
| `UPDATE_PRIVATE_KEY` | Sparkle Ed25519 private key (`generate_keys --account woven -x <file>`, `tools/appcast.sh`) |

Public update key comes from `app/branding/update-key` (overridden by `UPDATE_PUBLIC_KEY` if set).

The Developer ID provisioning profile is committed at `app/entitlements/developer-id.provisionprofile` so releases never call Apple's API. `tools/check-profile.sh` rejects a profile that doesn't match `MAC_CERTIFICATE_P12`, App ID `938WK3V9K9.app.woven.browser`, every key in `app/entitlements/release.plist`, or expires within 30 days (warns within 60 days so security releases aren't blocked). `tools/start-signed.sh` verifies macOS's entitlement/profile check after signing and again from the DMG. Renew the profile in Apple Developer Portal whenever the certificate (expires 2027-02-01) or `release.plist` keys change.

**Crash report symbols** (`tools/symbols.sh`). Requires secret `SENTRY_AUTH_TOKEN` (org debug-file upload scope) and variables `SENTRY_URL`, `SENTRY_ORG`, `SENTRY_PROJECT` (`https://de.sentry.io`, `ilo-rg`, `ilo`). Each OS job uploads its own; `app/build.sh prod` uploads the Mac's with the same four variables in its environment, including engine dSYMs fetched via `engine/fetch.sh symbols`. Without the token, packages still build with a warning. Missing Mac engine dSYMs can be uploaded later via `mac-symbols.yml`.

**Linux Flatpak repository** (`tools/flatpak-repo.sh`). Static OSTree repo in Cloudflare R2; without all of these, no Linux files or draft are produced:

| Secret / Variable | Purpose |
|---|---|
| `FLATPAK_GPG_KEY` | ASCII-armoured signing key, no passphrase |
| `R2_BUCKET`, `R2_ENDPOINT` | Bucket name and `https://<account-id>.r2.cloudflarestorage.com` |
| `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` | R2 token with Object Read & Write on that bucket alone |
| `FLATPAK_REPO_URL` (variable) | Permanent public bucket URL (e.g. `https://flatpak.<domain>/`) |

Trap for initial setup or forks: keep an offline backup of `FLATPAK_GPG_KEY` (`gpg --quick-gen-key "woven Flatpak repository" rsa4096 sign never`) and never change the key or `FLATPAK_REPO_URL` — existing Flatpak installs pin both and a new key strands them.

**Site** (`site/wrangler.jsonc`). Secrets live in GitHub environment `wovenbrowser.com` (restricted to `main` and `v*` tags):

| In environment `wovenbrowser.com` | Purpose |
|---|---|
| `CLOUDFLARE_API_TOKEN` (secret) | Workers Scripts Edit on the account |
| `CLOUDFLARE_ACCOUNT_ID` (secret) | Cloudflare account ID |
| `SITE_DEPLOY` (variable) | Set to `live` to deploy wovenbrowser.com on pushes to `main` and published releases; unset uploads previews only |

Trap: reusable workflows (`site.yml`) don't inherit environment secrets unless callers (`ci.yml`, `release.yml`) pass them explicitly, and fail silently if omitted. Manual fallback: `gh workflow run site.yml --ref main` deploys to `woven-site-preview` on workers.dev; add `-f live=true` to deploy wovenbrowser.com.

**Outside this repository:**

| Secret | Purpose |
|---|---|
| `ENGINE_RELEASE_TOKEN` | Fine-grained token with Contents R/W on `MartinPTielemans/ilo-engine` alone |
| `RELEASE_WEBHOOK_URL`, `RELEASE_WEBHOOK_KEY` | Announcement bot webhook (`POST {"tag", "url"}` with bearer key) |
