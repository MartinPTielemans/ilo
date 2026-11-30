const fs = require("node:fs");

const SPLIT_KEYS = /^core\/split_keys_layouts\.txt$/;

const JOBS = {
  app_windows: [
    /^app\/platform\/windows\//,
    /^app\/windows\//,
    /^app\/patches\/gpui-windows-embedded\.patch$/,
    /^app\/build\.rs$/,
    /^app\/Cargo\.toml$/,
    /^\.github\/workflows\/app-windows\.yml$/,
    SPLIT_KEYS,
  ],
  core_linux: [/^core\//, /^engine\//, /^\.github\/workflows\/core-linux\.yml$/],
  app_linux: [/^app\//, /^core\/public\//, SPLIT_KEYS, /^\.github\/workflows\/app-linux\.yml$/],
  app_mac: [
    /^app\/(?!check\/)/,
    /^core\/public\//,
    SPLIT_KEYS,
    /^\.github\/workflows\/app-mac\.yml$/,
  ],
  engine_windows: [
    /^core\//,
    /^engine\//,
    /^\.github\/workflows\/engine-windows\.yml$/,
    /^\.github\/actions\/engine-windows-stage\//,
  ],
  mobile_ios: [
    /^mobile\//,
    /^core\/sync/,
    /^core\/site_searches\.cc$/,
    /^app\/design\/tokens\.toml$/,
    /^app\/ublock\.ini$/,
    /^\.github\/workflows\/mobile-ios\.yml$/,
  ],
  site: [/^site\//, /^\.github\/workflows\/site\.yml$/],
};

const RUNS_EVERYTHING = [
  /^\.github\/workflows\/ci\.yml$/,
  /^\.github\/scripts\/tree-proven\.sh$/,
  /^\.github\/actions\/tree-proof\//,
  /^\.github\/scripts\/ci-changes\.cjs$/,
  /^\.github\/actions\/ci-changes\//,
  /^tools\/core-same\.sh$/,
];

const INERT = [
  /^docs\//,
  /^(LICENSE|NOTICE|\.gitignore)$/,
  /^spikes\//,
  /^tools\//,
  /^\.github\/(ISSUE_TEMPLATE|triage)\//,
  /^\.github\/[^/]+\.td$/,
  /^\.github\/workflows\//,
];

function decide(files) {
  const needed = Object.fromEntries(Object.keys(JOBS).map((job) => [job, files === null]));
  for (const file of files ?? []) {
    if (file.endsWith(".md")) continue;
    const owners = Object.keys(JOBS).filter((job) => JOBS[job].some((rule) => rule.test(file)));
    if (owners.length > 0) {
      for (const job of owners) needed[job] = true;
    } else if (RUNS_EVERYTHING.some((rule) => rule.test(file)) || !INERT.some((rule) => rule.test(file))) {
      console.error(`Runs everything: ${file}`);
      for (const job of Object.keys(needed)) needed[job] = true;
    }
  }
  return needed;
}

function main() {
  const args = process.argv.slice(2);
  const pathsIndex = args.indexOf("--paths");
  const files =
    pathsIndex === -1
      ? null
      : fs.readFileSync(args[pathsIndex + 1], "utf8").split("\n").filter(Boolean);
  for (const [job, needed] of Object.entries(decide(files))) console.log(`${job}=${needed}`);
}

module.exports = { decide };

if (require.main === module) main();
