import { PLATFORMS, STAGE } from "./downloads";

export const FAQ: { question: string; answer: string }[] = [
  {
    question: "What is woven?",
    answer:
      "woven is a free, open-source web browser for Mac, Windows and Linux, built on Chromium. It keeps everything you have open in Spaces, down a sidebar that tidies itself, and lets you hand a thread to your own assistant, which works in tabs of its own while you keep browsing.",
  },
  {
    question: "What is a thread?",
    answer:
      "A thread is something you hand over to your own assistant, Claude or ChatGPT, such as comparing prices or filling in a form. It works in tabs of its own, never your other tabs, and stops before sending a message as you, ordering or paying, unless you give that thread full access.",
  },
  {
    question: "Which assistants work with woven?",
    answer:
      "Claude and ChatGPT. Sign in with the account you already have: woven runs Claude Code or Codex on your computer, under your plan. woven has no AI service of its own.",
  },
  {
    question: "Can a thread see my passwords?",
    answer:
      "No. A thread never sees your passwords, your cookies or your other tabs, and a field it reads says only whether it's filled. What it reads in its own tabs goes to your assistant's company, under your account.",
  },
  {
    question: "Is woven free?",
    answer:
      "Yes. woven is free to use, with no ads and no licence checks, and it's open source under the GPL-3.0. Threads run on your own Claude or ChatGPT account.",
  },
  {
    question: "Is woven open source?",
    answer:
      "Yes. woven’s own code is under the GPL-3.0, and its source is on GitHub at github.com/tielemans-dev/woven.",
  },
  {
    question: "What is woven built on?",
    answer:
      "woven is built on ungoogled-chromium, which cuts Chromium's calls to Google, with an interface of its own written in Rust with GPUI. Sites see Chromium, so they work as they would on any browser built on it.",
  },
  {
    question: "Can my own agent use woven?",
    answer:
      "Yes. Claude Code, Codex or any other MCP client can work in woven through its built-in local MCP server, in tabs of its own, with the same limits as a thread. You can turn outside access off in Settings.",
  },
  {
    question: "Which computers does woven run on?",
    answer: `${PLATFORMS.map((platform) => `${platform.name}: ${platform.needs.charAt(0).toLowerCase()}${platform.needs.slice(1)}`).join(". ")}. woven is ${STAGE} on all three.`,
  },
  {
    question: "Does woven work with Chrome extensions?",
    answer:
      "Yes. Chrome's extensions work in woven: install them from the Chrome Web Store, and find them in the Extensions menu.",
  },
  {
    question: "Does woven block ads?",
    answer:
      "Yes. woven blocks ads and trackers from the first page with uBlock Origin, built in. You can turn blocking off for a site in Site Controls, or everywhere in Settings › Privacy.",
  },
  {
    question: "Does woven collect my data?",
    answer:
      "Only one anonymous count a day, and only if you turn it on. woven asks once during setup, and you can change your choice in Settings › Privacy. The count says which version of woven you have, your operating system and chip, and whether it's the copy's first count or its first this week or month. It has no ID and nothing about the pages you visit or what you do in woven. Crash reports leave your computer only if you choose to send them. wovenbrowser.com/privacy lists every service woven talks to.",
  },
  {
    question: "Can I move my tabs and bookmarks to woven?",
    answer:
      "Yes. The first time woven opens, it offers to bring your open tabs, bookmarks and history from another browser on your computer. Skip it, and it’s in Settings later.",
  },
  {
    question: "Does woven sync between computers?",
    answer:
      "Yes, with a woven account, end-to-end encrypted. It syncs your Spaces and your first profile's bookmarks, passwords and open tabs, encrypted with 24 recovery words only your devices have. It uses woven's server unless you run your own, and needs no Google account.",
  },
  {
    question: "Was woven called ilo?",
    answer:
      "Yes. woven was called ilo until it was renamed in 2026. Its releases before then came out under that name.",
  },
  {
    question: "Who makes woven?",
    answer:
      "woven is made by Martin P. Tielemans, in the open. Because it's GPL, if he ever stops, anyone can carry on from the code.",
  },
];

export const faqData = () => ({
  "@context": "https://schema.org",
  "@type": "FAQPage",
  mainEntity: FAQ.map(({ question, answer }) => ({
    "@type": "Question",
    name: question,
    acceptedAnswer: { "@type": "Answer", text: answer },
  })),
});
