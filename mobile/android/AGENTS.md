# ilo for Android

The browser the owner uses on the phone, in place of Chrome, not a companion beside it. Sync with ilo on the computer is what makes it ilo: the same Spaces, pinned tabs and Today tabs. The test for phone work is a week without Chrome.

It's native Kotlin in `mobile/android`, and paths below start there. This file adds to the root `AGENTS.md` for work under `mobile/`.

## What differs from the desktop

- **The engine is Android's system WebView** (Chromium underneath, updated by Google), because shipping ilo's own ungoogled-chromium on Android is a platform decision the owner hasn't made. The root's Chromium, core and GPUI rules have nothing here to apply to; the rest of it holds. When the owner takes the bundled-engine path, everything in `browser/` behind the `PageEngine` seam is what changes.
- **No agent drives the phone app**, so the root's "UI and agents" surface has no phone side yet.
- **The phone's look is Material You's**, in `ui/Theme.kt`: ilo's brand accent alone, dynamic colour off, sizes and motion from the platform, never from the desktop's sidebar made small.

## The blocking engine

`blocking/` parses EasyList-format lists in Kotlin and answers WebView's `shouldInterceptRequest` on any thread. The defaults are six lists: EasyList, uBlock's own filters, AdGuard's mobile-ads list, EasyPrivacy, and the two cookie-notice lists, each fetched from the address uBlock's `assets.json` catalog names for it, with a seed shipped in `assets/filters/` so a fresh install blocks before its first fetch. A list URL the user adds runs for every kind. A rule format the parser doesn't know is skipped, never a crash: a real list updates every week and must always load.

## The sync contract

`sync/` writes what `core/sync_spaces.cc` reads, in the messages `core/sync_spaces.proto` defines, the same contract as the iPhone's `IloSync` (`mobile/ios/Sync`). Its codec is written by hand, so nothing compiles the two sides together: a field one side changes still builds on both and loses data at the next sync. A change to either side changes both in one PR, with a test on each.

- **What a device shows of the account is that device's choice.** Hiding a tile on the phone never changes the account.
- **What changes the account must be something the desktop understands**, since every computer on the account reads it.
- **A saved password is Chromium's own record, under the name `core/sync_guard.cc` gives it.** The phone makes that name by hand, and a desktop drops a record whose name doesn't fit without saying so. A change to either side's name changes both.

## The ways to hurt yourself

1. **Reaching the real account.** Tests and agents sign in only to a local ilo-server, with throwaway `check-…@example.org` addresses: a write to a real account syncs to every device on it. A test that needs the server skips without it; report a skip, not a pass.
2. **Showing a secret.** Never read, print or log a password, cookie, token, recovery word, username or decrypted account data, outside a test's own made-up data: a log outlives the run that wrote it.
3. **Trusting a certificate the system doesn't.** The Allow button on a certificate warning adds an exception pinned to that one certificate's SHA-256, in memory, until ilo quits: never written to disk, never synced, and a new certificate at the same address gets the warning again. Keep it that way.
4. **Calling it smooth.** The emulator proves nothing about frame rate. Say "looks right in frames", and leave "smooth" to the owner's phone.

## Verifying

JDK 21, Android SDK 36, Gradle 9.9.1. `local.properties` names the SDK; it isn't in the tree.

```sh
cd mobile/android
gradle :app:testDebugUnitTest   # the unit tests, plain JVM
gradle :app:assembleDebug       # the debug APK, at app/build/outputs/apk/debug/
```

- **Done** is the unit tests green, the APK built, and a look at it running, in light and in dark, on an emulator (`system-images;android-37.0;google_apis;arm64-v8a` is installed). The emulator is headless: capture the screen (`adb exec-out screencap`), don't open its window on the owner's screen.
- **Nothing of the engine can be unit-tested on the JVM.** What's testable is: the filter parser and matcher, the sync codec and crypto, tabs state, certificate exceptions, address resolution. What isn't says so in its test plan and shows in the emulator instead.

## Versions

- **The version is in `app/build.gradle.kts`**: `versionName`, and `versionCode`, which goes up with every release.
- **A phone release is the tag `android-v<version>`**, as the iPhone's is `ios-v<version>`. The APK is signed by the owner; no signing secret is in the repository.