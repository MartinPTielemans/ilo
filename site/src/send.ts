import { PLATFORM_LIST } from "./downloads";
import { SITE } from "./seo";

export const SEND_LABEL = { full: "Send woven to my computer", brief: "Send to my computer" };

export const SEND = {
  title: "woven",
  text: `woven, a free, open-source browser for ${PLATFORM_LIST}`,
  url: `${SITE}/`,
};

export type Sent = typeof SEND;

export function mailFor(sent: Sent) {
  return `mailto:?subject=${encodeURIComponent(sent.title)}&body=${encodeURIComponent(`${sent.text}\n${sent.url}`)}`;
}
