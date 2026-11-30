import { PLATFORMS, type Platform, downloadUrl } from "../downloads";

export function DownloadLink({ className, platform }: { className: string; platform?: Platform }) {
  const one = platform ?? PLATFORMS[0];
  return (
    <a className={className} href={downloadUrl(one)} data-get={platform?.id ?? ""}>
      {`Download for ${one.name}`}
    </a>
  );
}
