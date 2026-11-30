import { PLATFORMS, type Platform, SOURCE, downloadUrl } from "./downloads";

export const SITE = "https://wovenbrowser.com";

export const FEED = "/changelog.xml";

export const SHARE_IMAGE = {
  url: `${SITE}/media/og.jpg`,
  width: 1200,
  height: 630,
  alt: 'woven\'s wordmark over the words "a browser you get to keep.", on a green field of dots',
};

export function pageHead({
  path,
  title,
  description,
  data,
}: {
  path: string;
  title: string;
  description: string;
  data?: object;
}) {
  const url = path === "/" ? `${SITE}/` : `${SITE}${path}`;
  return {
    meta: [
      { title },
      { name: "description", content: description },
      { property: "og:title", content: title },
      { property: "og:description", content: description },
      { property: "og:url", content: url },
      { name: "twitter:title", content: title },
      { name: "twitter:description", content: description },
      ...(data ? [{ "script:ld+json": data }] : []),
    ],
    links: [{ rel: "canonical", href: url }],
  };
}

export const platformHead = (id: Platform["id"]) => {
  const { name, needs } = PLATFORMS.find((one) => one.id === id)!;
  return pageHead({
    path: `/${id}`,
    title: `woven for ${name}: a free, open-source browser`,
    description: `Download woven for ${name}, a free, open-source browser on Chromium (${needs.charAt(0).toLowerCase() + needs.slice(1)}): every part of your life in its own Space, a sidebar that tidies itself, one bar for every command and uBlock Origin built in.`,
  });
};

export const SITE_META = [
  { property: "og:site_name", content: "woven" },
  { property: "og:type", content: "website" },
  { property: "og:locale", content: "en_US" },
  { property: "og:image", content: SHARE_IMAGE.url },
  { property: "og:image:type", content: "image/jpeg" },
  { property: "og:image:width", content: String(SHARE_IMAGE.width) },
  { property: "og:image:height", content: String(SHARE_IMAGE.height) },
  { property: "og:image:alt", content: SHARE_IMAGE.alt },
  { name: "twitter:card", content: "summary_large_image" },
  { name: "twitter:image", content: SHARE_IMAGE.url },
  { name: "twitter:image:alt", content: SHARE_IMAGE.alt },
];

const OS: Record<(typeof PLATFORMS)[number]["id"], string> = {
  mac: "macOS",
  windows: "Windows",
  linux: "Linux",
};

export function structuredData(description: string) {
  return {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "WebSite",
        "@id": `${SITE}/#website`,
        name: "woven",
        alternateName: "woven browser",
        url: `${SITE}/`,
        inLanguage: "en",
      },
      {
        "@type": "SoftwareApplication",
        name: "woven",
        alternateName: "woven browser",
        description,
        url: `${SITE}/`,
        image: SHARE_IMAGE.url,
        screenshot: SHARE_IMAGE.url,
        applicationCategory: "BrowserApplication",
        operatingSystem: PLATFORMS.map((platform) => OS[platform.id]).join(", "),
        downloadUrl: PLATFORMS.map(downloadUrl),
        featureList: [
          "Spaces, each with its own tabs and colour",
          "Profiles that keep logins apart",
          "A sidebar whose tabs archive themselves",
          "One command bar for addresses, searches, tabs and commands",
          "Split view",
          "Chrome Web Store extensions",
          "uBlock Origin built in",
          "No account needed, and no ads",
        ],
        isAccessibleForFree: true,
        offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
        license: "https://www.gnu.org/licenses/gpl-3.0.html",
        sameAs: [SOURCE],
        author: {
          "@type": "Person",
          name: "Martin P. Tielemans",
          url: "https://github.com/MartinPTielemans",
        },
      },
    ],
  };
}
