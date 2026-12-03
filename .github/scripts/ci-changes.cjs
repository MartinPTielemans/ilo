const fs = require("node:fs");

const LAYOUT_TABLES = /^core\/(split|tab)_keys_layouts\.txt$/;

const JOBS = {
  app_windows: [
    /^app\/platform\/windows\//,
    /^app\/windows\//,
    /^app\/patches\/gpui-windows-embedded\.patch$/,
    /^app\/build\.rs$/,
    /^app\/Cargo\.toml$/,
    /^\.github\/workflows\/app-windows\.yml$/,
    LAYOUT_TABLES,
  ],
  core_linux: [/^core\//, /^engine\//, /^\.github\/workflows\/core-linux\.yml$/],
  app_linux: [
    /^app\//,
    /^core\/public\//,
    LAYOUT_TABLES,
    /^tools\/(headless|parity)\.sh$/,
    /^\.github\/workflows\/app-linux\.yml$/,
    /^\.github\/actions\/apt-install\//,
    /^\.github\/scripts\/apt-mirrors\.sh$/,
  ],
  app_mac: [
    /^app\/(?!check\/)/,
    /^core\/public\//,
    LAYOUT_TABLES,
    /^\.github\/workflows\/app-mac\.yml$/,
  ],
  engine_windows: [
    /^core\//,
    /^engine\//,
    /^\.github\/workflows\/engine-windows\.yml$/,
    /^\.github\/actions\/engine-windows-stage\//,
  ],
  mobile_ios: [
    /^mobile\/ios\//,
    /^mobile\/AGENTS\.md$/,
    /^mobile\/CLAUDE\.md$/,
    /^core\/sync/,
    /^core\/site_searches\.cc$/,
    /^app\/design\/tokens\.toml$/,
    /^app\/ublock\.ini$/,
    /^\.github\/workflows\/mobile-ios\.yml$/,
  ],
  mobile_android: [
    /^mobile\/android\//,
    /^\.github\/workflows\/mobile-android\.yml$/,
  ],
  site: [/^site\//, /^\.github\/workflows\/site\.yml$/],
  check_scripts: [
    /^app\/check\.sh$/,
    /^app\/check\/([^/]+\/)?[^/]+\.sh$/,
    /^app\/check\/quarantine\./,
    /^app\/src\//,
    /^app\/platform\//,
    /^core\//,
    /^tools\//,
    /^\.github\/workflows\//,
    /^\.github\/sparkle-mac-proof\/[^/]+\.sh$/,
    /^\.github\/scripts\/(runs|main-check|main-check-seen-test)\.sh$/,
  ],
  browser: [
    /^app\/(?!platform\/windows\/|windows\/|check\/[^/]+\.sh$)/,
    /^app\/check\/(lib|load|tabs|keys|blank|everyday|quarantine)\.sh$/,
    /^core\/public\//,
    LAYOUT_TABLES,
    /^engine\/(fetch\.sh|prebuilt\.ini)$/,
    /^tools\/(window-screenshot\.(sh|swift)|headless\.sh)$/,
    /^\.github\/workflows\/check-(mac|linux)\.yml$/,
    /^\.github\/scripts\/(runs|main-check|app-artifact)\.sh$/,
  ],
};

const CORE_IMPL = [/^core\/(?!public\/|(split|tab)_keys_layouts\.txt$)/, /^engine\/series$/];

const RUNS_EVERYTHING = [
  /^\.github\/workflows\/ci\.yml$/,
  /^\.github\/scripts\/tree-proven\.sh$/,
  /^\.github\/actions\/tree-proof\//,
  /^\.github\/scripts\/ci-changes\.(cjs|sh)$/,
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
  let runsAll = files === null;
  let touchesCoreImpl = false;
  for (const file of files ?? []) {
    if (file.endsWith(".md")) continue;
    if (CORE_IMPL.some((rule) => rule.test(file))) touchesCoreImpl = true;
    const owners = Object.keys(JOBS).filter((job) => JOBS[job].some((rule) => rule.test(file)));
    if (owners.length > 0 && !RUNS_EVERYTHING.some((rule) => rule.test(file))) {
      for (const job of owners) needed[job] = true;
    } else if (RUNS_EVERYTHING.some((rule) => rule.test(file)) || !INERT.some((rule) => rule.test(file))) {
      console.error(`Runs everything: ${file}`);
      runsAll = true;
      for (const job of Object.keys(needed)) needed[job] = true;
    }
  }
  if (!runsAll && touchesCoreImpl) needed.browser = false;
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
