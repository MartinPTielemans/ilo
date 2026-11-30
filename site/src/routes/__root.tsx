import { Asset, createRootRoute, useTags } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { FEED, SITE_META } from "../seo";
import css from "../styles.css?url";

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1" },
      { name: "theme-color", content: "#07803F" },
      ...SITE_META,
    ],
    links: [
      { rel: "icon", href: "/favicon.ico", sizes: "32x32" },
      { rel: "icon", href: "/favicon.svg", type: "image/svg+xml" },
      { rel: "apple-touch-icon", href: "/apple-touch-icon.png" },
      {
        rel: "preload",
        href: "/fonts/figtree.woff2",
        as: "font",
        type: "font/woff2",
        crossOrigin: "anonymous",
      },
      { rel: "stylesheet", href: css },
      { rel: "alternate", type: "application/atom+xml", title: "woven's changelog", href: FEED },
    ],
  }),
  shellComponent: Document,
});

function Document({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <head>
        <Head />
      </head>
      <body>
        {children}
        {import.meta.env.DEV && (
          <script type="module" dangerouslySetInnerHTML={{ __html: RELOAD }} />
        )}
      </body>
    </html>
  );
}

const RELOAD = `import { createHotContext } from "/@vite/client";
createHotContext("/page").on("woven:changed", () => location.reload());`;

function Head() {
  return useTags()
    .filter((tag) => !(tag.tag === "link" && tag.attrs?.rel === "modulepreload"))
    .map((tag) => <Asset {...tag} key={JSON.stringify(tag)} />);
}
