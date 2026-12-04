# wovenbrowser.com

The website for woven, an open-source browser, in the browser's repository.

It's [TanStack Start](https://tanstack.com/start) on [Vite+](https://viteplus.dev/guide), with
every page prerendered to static HTML. With Vite+'s `vp` installed:

```sh
vp install
vp dev      # the site with hot reload
vp check    # formatting, lint and types
vp test
vp build    # static files in dist/client
```

It's served from Cloudflare at [wovenbrowser.com](https://wovenbrowser.com). A push to main that
changes `site/` deploys there, and so does publishing a release of woven, which brings its changelog
entry (`.github/workflows/extras.yml`). The secrets and the switch it needs are in
`docs/releasing.md`.

The site's code is MIT-licensed (see `LICENSE`). The woven name and logo are trademarks and aren't
covered by that license.
