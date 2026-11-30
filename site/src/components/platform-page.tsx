import type { ReactNode } from "react";
import { RELEASES, published } from "../changelog";
import { PLATFORMS, type Platform, STAGE } from "../downloads";
import { DownloadLink } from "./download";
import { Shell } from "./shell";

type Id = Platform["id"];

type Capture = { name: string; alt: string; credit: string };

const COPY: Record<Id, { install: ReactNode; differs: ReactNode; capture?: Capture }> = {
  mac: {
    capture: {
      name: "space-lisbon",
      alt: "woven on a Mac, in a Space called Lisbon: a warm brown sidebar with a map pinned, three tabs for the trip, and Wikivoyage's guide to Lisbon open.",
      credit: "The capture shows Wikivoyage (CC BY-SA).",
    },
    install: <p>Open the download and drag woven into Applications.</p>,
    differs: (
      <p>
        Netflix and other protected video play in macOS's own web engine, so woven downloads nothing
        for them.
      </p>
    ),
  },
  windows: {
    install: (
      <p>
        Run the installer, which installs woven for you alone and asks for no administrator. It
        isn't signed yet, so Windows may say it protected your PC: choose More info, then Run
        anyway.
      </p>
    ),
    differs: (
      <p>
        Netflix and other protected video play with Windows' own PlayReady, so woven downloads
        nothing for them.
      </p>
    ),
  },
  linux: {
    install: (
      <>
        <p>
          woven is a Flatpak. Open the download with your software centre, or run{" "}
          <code>flatpak install --user woven-linux-x86_64.flatpak</code> where you saved it. Flatpak
          fetches the runtime woven runs on from Flathub if you don't have it.
        </p>
        <p>woven runs natively on Wayland.</p>
      </>
    ),
    differs: (
      <p>
        Netflix and other protected video need Google's Widevine module, which woven doesn't ship.
        Once you allow protected video, woven downloads it for you, and Settings removes it again.
      </p>
    ),
  },
};

const platform = (id: Id) => PLATFORMS.find((one) => one.id === id)!;

export function PlatformPage({ id }: { id: Id }) {
  const one = platform(id);
  const copy = COPY[id];
  const newest = published(
    RELEASES,
    import.meta.env.WOVEN_PUBLISHED ?? import.meta.env.ILO_PUBLISHED,
  )[0];
  const updates =
    id === "linux"
      ? "Flatpak updates woven with your other Flatpak apps."
      : "woven updates itself. To look now, choose Check for Updates… in the woven menu, or type “update” in the command bar.";
  return (
    <Shell fine={copy.capture?.credit}>
      <div className="top">
        <div data-clear="0">
          <h1>woven for {one.name}</h1>
          <p className="lede">
            A free, open-source browser {STAGE} for {one.name}: every part of your life in its own
            Space, a sidebar that tidies itself and one bar for every command. Built on Chromium, so
            your sites and Chrome's extensions work.
          </p>
        </div>
        <DownloadLink className="btn" platform={one} />
        {newest && (
          <p className="note" data-clear="0">
            <a href="/changelog">
              woven {newest.version}, {newest.date}
            </a>
          </p>
        )}
      </div>
      <div className="cols alone">
        <div>
          {copy.capture && (
            <figure className="capture">
              <img
                src={`/media/${copy.capture.name}-1x.webp`}
                srcSet={`/media/${copy.capture.name}-1x.webp 1x, /media/${copy.capture.name}.webp 2x`}
                width={1280}
                height={800}
                alt={copy.capture.alt}
              />
            </figure>
          )}
          <dl className="list rows">
            <div>
              <dt>Needs</dt>
              <dd>{one.needs}.</dd>
            </div>
            <div>
              <dt>Installing</dt>
              <dd>
                {copy.install}
                <p>
                  To bring your tabs, bookmarks and history from another browser, choose Import from
                  Other Browsers… in the woven menu, or type “import” in the command bar.
                </p>
              </dd>
            </div>
            <div>
              <dt>Updates</dt>
              <dd>
                {updates} What changed is in the <a href="/changelog">changelog</a>.
              </dd>
            </div>
            <div>
              <dt>Privacy</dt>
              <dd>
                <p>
                  woven blocks ads and trackers with uBlock Origin, built in, and needs no account.
                  It sends one anonymous count a day only if you turn that on, and crash reports
                  only if you say so. <a href="/privacy">Privacy</a> lists every service it talks
                  to.
                </p>
                {copy.differs}
              </dd>
            </div>
            <div>
              <dt>Learning woven</dt>
              <dd>
                <a href="/help">Help</a> is the short version of how woven works: Spaces, tabs, the
                command bar, split view and extensions.
              </dd>
            </div>
          </dl>
        </div>
      </div>
    </Shell>
  );
}
