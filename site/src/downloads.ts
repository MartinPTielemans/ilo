export const PLATFORMS = [
  {
    id: "mac",
    name: "Mac",
    file: "woven-mac-arm64.dmg",
    note: "Apple silicon",
    needs: "macOS 15 Sequoia or later, on Apple silicon",
  },
  {
    id: "windows",
    name: "Windows",
    file: "woven-windows-x64-setup.exe",
    note: "64-bit",
    needs: "64-bit Windows 10 or later",
  },
  {
    id: "linux",
    name: "Linux",
    file: "woven-linux-x86_64.flatpak",
    note: "x64",
    needs: "A Flatpak, for x64",
  },
] as const;

export type Platform = (typeof PLATFORMS)[number];

export const STAGE = "in beta";

export const SOURCE = "https://github.com/MartinPTielemans/woven";
const RELEASES = `${SOURCE}/releases`;

export const downloadUrl = (platform: Platform) => `${RELEASES}/latest/download/${platform.file}`;

export const PLATFORM_LIST = PLATFORMS.map((platform) => platform.name)
  .join(", ")
  .replace(/, ([^,]*)$/, " and $1");

export function runsWoven(agent: string, touches = 0) {
  return !/Android|iPhone|iPad|CrOS/.test(agent) && !(/Macintosh/.test(agent) && touches > 1);
}

export function platformIdFor(agent: string): Platform["id"] | undefined {
  return /Android|iPhone|iPad|CrOS/.test(agent)
    ? undefined
    : /Windows/.test(agent)
      ? "windows"
      : /Linux|X11/.test(agent)
        ? "linux"
        : /Mac/.test(agent)
          ? "mac"
          : undefined;
}

export function platformFor(agent: string): Platform {
  const id = platformIdFor(agent);
  return PLATFORMS.find((platform) => platform.id === id) ?? PLATFORMS[0];
}
