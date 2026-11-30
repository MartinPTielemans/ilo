const assert = require("node:assert/strict");
const test = require("node:test");
const { decide } = require("./ci-changes.cjs");

function started(...paths) {
  return Object.entries(decide(paths))
    .filter(([, needed]) => needed)
    .map(([job]) => job)
    .sort();
}

test("the split keys' table runs the core's jobs and the UI's tests on each OS", () => {
  assert.deepEqual(started("core/split_keys_layouts.txt"), [
    "app_linux",
    "app_mac",
    "app_windows",
    "core_linux",
    "engine_windows",
  ]);
});

test("another core file runs the core's jobs alone", () => {
  assert.deepEqual(started("core/tab.cc"), ["core_linux", "engine_windows"]);
});
