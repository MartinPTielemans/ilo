import { PLATFORM_LIST } from "./downloads";
import { SITE } from "./seo";

export const SEND_LABEL = { full: "Send ilo to my computer", brief: "Send to my computer" };

export const SEND = {
  title: "ilo",
  text: `ilo, a free, open-source browser for ${PLATFORM_LIST}`,
  url: `${SITE}/`,
};

export type Sent = typeof SEND;

export function mailFor(sent: Sent) {
  return `mailto:?subject=${encodeURIComponent(sent.title)}&body=${encodeURIComponent(`${sent.text}\n${sent.url}`)}`;
}
