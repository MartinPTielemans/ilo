const assert = require("node:assert/strict");
const test = require("node:test");
const { decide } = require("./ci-changes.cjs");

function started(...paths) {
  return Object.entries(decide(paths))
    .filter(([, needed]) => needed)
    .map(([job]) => job)
    .sort();
}

test("the split and tab keys' tables run the core's jobs, the UI's tests on each OS and the browser checks", () => {
  for (const table of ["core/split_keys_layouts.txt", "core/tab_keys_layouts.txt"]) {
    assert.deepEqual(started(table), [
      "app_linux",
      "app_mac",
      "app_windows",
      "browser",
      "check_scripts",
      "core_linux",
      "engine_windows",
    ]);
  }
});

test("an internal core file runs the core's jobs, not the browser checks", () => {
  assert.deepEqual(started("core/tab.cc"), ["check_scripts", "core_linux", "engine_windows"]);
});

test("the core's C header runs the UI's tests and the browser checks", () => {
  assert.deepEqual(started("core/public/browser_core.h"), [
    "app_linux",
    "app_mac",
    "browser",
    "check_scripts",
    "core_linux",
    "engine_windows",
  ]);
});

test("a check script in the PR subset runs the browser checks, and another does not", () => {
  assert.deepEqual(started("app/check/tabs.sh"), ["app_linux", "browser", "check_scripts"]);
  assert.deepEqual(started("app/check/lib.sh"), ["app_linux", "browser", "check_scripts"]);
  assert.deepEqual(started("app/check/board.sh"), ["app_linux", "check_scripts"]);
});

test("Windows-only app files do not run the Mac and Linux browser checks", () => {
  assert.ok(!started("app/platform/windows/host.cc").includes("browser"));
  assert.ok(!started("app/windows/Cargo.toml").includes("browser"));
});

test("an app PR that also changes core C++ or engine/series skips the browser checks", () => {
  assert.ok(!started("app/src/shell.rs", "core/tab.cc").includes("browser"));
  assert.ok(!started("app/src/shell.rs", "engine/series").includes("browser"));
  assert.ok(started("app/src/shell.rs", "core/public/browser_core.h").includes("browser"));
});

test("engine fetch and capture/headless tools run the browser checks", () => {
  for (const file of [
    "engine/fetch.sh",
    "engine/prebuilt.ini",
    "tools/window-screenshot.sh",
    "tools/headless.sh",
  ]) {
    assert.ok(started(file).includes("browser"), file);
  }
});

test("the engine's series runs the core's jobs, not the browser checks", () => {
  assert.deepEqual(started("engine/series"), ["core_linux", "engine_windows"]);
});

test("a workflow runs the check scripts alone, but ci.yml still runs everything", () => {
  assert.deepEqual(started(".github/workflows/labels.yml"), ["check_scripts"]);
  assert.equal(started(".github/workflows/ci.yml").length, Object.keys(decide([])).length);
});

test("docs run nothing", () => {
  assert.deepEqual(started("docs/roadmap.md", "docs/x.txt"), []);
});

test("the phone's and the Android app's changes start their own job alone", () => {
  // Each mobile platform owns its half of mobile/, so one change starts one job.
  assert.deepEqual(started("mobile/ios/ilo/App.swift"), ["mobile_ios"]);
  assert.deepEqual(started("mobile/android/app/src/main/res/values/strings.xml"), ["mobile_android"]);
});
