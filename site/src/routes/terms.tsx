import { createFileRoute } from "@tanstack/react-router";
import { TextPage } from "../components/text-page";
import { SOURCE } from "../downloads";
import { pageHead } from "../seo";

export const Route = createFileRoute("/terms")({
  head: () =>
    pageHead({
      path: "/terms",
      title: "Terms · woven",
      description: "The terms for using woven and its account service.",
    }),
  component: Terms,
});

const INDEX: [string, string][] = [
  ["browser", "The browser"],
  ["account", "The account service"],
  ["warranty", "No warranty"],
  ["questions", "Questions and changes"],
];

function Terms() {
  return (
    <TextPage
      title="Terms"
      index={INDEX}
      lead="The terms for using woven and its account service. Last changed 26 November 2026."
    >
      <section id="browser">
        <h2>The browser</h2>
        <p>
          woven is free software. You may use, study, change and share it under the{" "}
          <a href={`${SOURCE}/blob/main/LICENSE`}>GNU General Public License, version 3</a>, which
          is the whole of the terms for the browser itself.
        </p>
      </section>

      <section id="account">
        <h2>The account service</h2>
        <p>
          A woven account is optional and free to use. It signs you in and keeps your synced data,
          encrypted, as the <a href="/privacy">privacy page</a> describes. You can also run the
          server yourself from{" "}
          <a href="https://github.com/MartinPTielemans/ilo-server">its source</a>.
        </p>
        <ul>
          <li>
            <b>Keep your recovery words.</b> Your synced data is encrypted with them on your
            devices. Without them, nobody can recover it, us included.
          </li>
          <li>
            <b>Use it for yourself.</b> Don't use the service to attack, overload or probe it or
            anyone else, or to store data you have no right to. Accounts that do may be closed.
          </li>
          <li>
            <b>You can leave at any time.</b> Deleting your account deletes its data.
          </li>
        </ul>
      </section>

      <section id="warranty">
        <h2>No warranty</h2>
        <p>
          woven and its account service are provided as is, without warranty of any kind, to the
          extent the law allows. The service may change, and may be unavailable at times.
        </p>
      </section>

      <section id="questions">
        <h2>Questions and changes</h2>
        <p>
          Ask on <a href={`${SOURCE}/issues`}>GitHub</a>. Every change to this page is in{" "}
          <a href={`${SOURCE}/commits/main/site/src/routes/terms.tsx`}>the site's history</a>. A
          change to these terms changes the date above.
        </p>
      </section>
    </TextPage>
  );
}
