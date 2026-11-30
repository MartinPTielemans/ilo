import { TextPage } from "./text-page";

export function NotFound() {
  return (
    <>
      <title>Nothing here · woven</title>
      <meta name="robots" content="noindex" />
      <TextPage
        title="Nothing here"
        lead={
          <>
            There's no page at this address. woven's site is small: try{" "}
            <a href="/">the home page</a>, <a href="/help">Help</a> or{" "}
            <a href="/changelog">Changelog</a>.
          </>
        }
      />
    </>
  );
}
