# Releasing

Two tracks via `.github/workflows/release.yml` (builds ordered by `git rev-list --count`, never downgrading):
- **Releases**: annotated tag `v<version>` (`woven-updates` appcast).
- **Nightlies**: every 6 h from `main` (`woven-nightly` appcast, `APP_TRACK=nightly`, `tools/nightly-commit.sh` / `tools/nightly-release.sh`).

## Release branches & cutting a release

Minor branches are `release/<major>.<minor>` (cherry-pick fixes from `main` with `git cherry-pick -x`).

1. **Bump version** (`app/Cargo.toml`, `app/Cargo.lock`, `app/platform/linux/flatpak/app.woven.browser.metainfo.xml`) before gating so CI proves the tagged commit.
2. **Prebuilt engines**: dispatch `engine.yml` with `-f job=engine-linux` and `-f job=engine-windows-cross` for the target ref; build Mac on owner's Mac (`engine/build.sh` + `tools/mac-engine-publish.sh`).
3. **Gate**: Check on macOS, Windows, and Linux default runs must pass outside `app/check/quarantine.<os>`, plus `VM_RUNS` on owner's check VM (#2205). Never waive an unquarantined failure.
4. **Changelog**: merge `site/src/changelog.ts` entry before tagging (stays hidden until GitHub release publishes).
5. **Tag**: `git tag -a --cleanup=verbatim -F notes.md v<version> <commit> && git push origin v<version>` (`--cleanup=verbatim` keeps `##` headings; omit top title & contributor list; lightweight tags fail; manual `workflow_dispatch` runs a dry run).
6. **Publish draft**: always publish before building the next release (Linux doesn't follow unpublished drafts).
7. **winget**: open PR to `microsoft/winget-pkgs` with the run's `winget` artifact.

## Nightly controls

- Disable/re-enable by removing/restoring `app/branding/update-feed-nightly`.
- Branch trial: `gh workflow run release.yml --ref <branch> -f tag=woven-nightly-<name>` (clean up tags/releases after).

## Secrets, variables, and irreversible traps

- **Mac**: `MAC_CERTIFICATE_P12`, `MAC_CERTIFICATE_PASSWORD`, `MAC_NOTARY_KEY`, `MAC_NOTARY_KEY_ID`, `MAC_NOTARY_ISSUER_ID`, `UPDATE_PRIVATE_KEY` (Sparkle Ed25519; public half in `app/branding/update-key`). Renew `app/entitlements/developer-id.provisionprofile` before certificate expiry (`2027-02-01`) or `release.plist` changes (`tools/check-profile.sh`).
- **Symbols**: `SENTRY_AUTH_TOKEN`, `SENTRY_URL` (`https://de.sentry.io`), `SENTRY_ORG` (`ilo-rg`), `SENTRY_PROJECT` (`ilo`); backfill Mac dSYMs with `release.yml -f job=symbols`.
- **Flatpak R2 repo**: `FLATPAK_GPG_KEY`, `R2_BUCKET`, `R2_ENDPOINT`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `FLATPAK_REPO_URL`. **Irreversible trap**: keep an offline backup of `FLATPAK_GPG_KEY` and never rotate `FLATPAK_GPG_KEY` or `FLATPAK_REPO_URL` (strands existing installs).
- **Site (env `wovenbrowser.com`)**: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`, `SITE_DEPLOY=live`. **Traps**: reusable `extras.yml` only receives environment secrets if callers pass them explicitly; publishing a release runs the tag's `extras.yml` on `main`'s `site/`.
- **External**: `ENGINE_RELEASE_TOKEN` (Contents R/W on `MartinPTielemans/ilo-engine`), `RELEASE_WEBHOOK_URL`, `RELEASE_WEBHOOK_KEY`.
