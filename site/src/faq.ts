import { PLATFORMS, STAGE } from "./downloads";

export const FAQ: { question: string; answer: string }[] = [
  {
    question: "What is woven?",
    answer:
      "woven is a free, open-source web browser for Mac, Windows and Linux, built on Chromium. It keeps each part of your life in its own Space, down a sidebar that tidies itself, with one command bar for addresses, searches, open tabs and commands.",
  },
  {
    question: "Is woven free?",
    answer:
      "Yes. The whole browser is free on every computer it runs on, with no ads, no licence checks and no paid features. It's GPL-3.0, and it makes no money. If it ever does, the browser itself stays free; any charge would probably be for hosting a service you can also run yourself, such as sync.",
  },
  {
    question: "Is woven open source?",
    answer:
      "Yes. All of woven that runs on your computer is under the GPL-3.0, and its source is on GitHub at github.com/MartinPTielemans/woven.",
  },
  {
    question: "What is woven built on?",
    answer:
      "woven is built on ungoogled-chromium, which cuts Chromium's calls to Google, with an interface of its own written in Rust with GPUI. Sites work as they do in Chrome.",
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
      "Yes. woven blocks ads and trackers from the first page with uBlock Origin, built in. You can turn blocking off for a site in Site Controls, or everywhere in Settings.",
  },
  {
    question: "Does woven collect my data?",
    answer:
      "Only one anonymous count a day, and only if you turn it on. woven asks once during setup, and you can change your choice in Settings › Privacy. The count says which version of woven you have, your operating system and chip, and whether it's the copy's first run or its first count this week or month. It has no ID and nothing about the pages you visit or what you do in woven. woven needs no account and has no ads. Crash reports leave your computer only if you choose to send them. wovenbrowser.com/privacy lists every service woven talks to.",
  },
  {
    question: "Can I move my tabs and bookmarks to woven?",
    answer:
      "Yes. Choose Import from Other Browsers… in the woven menu, or type “import” in the command bar, to bring your tabs, bookmarks and history from another browser.",
  },
  {
    question: "Does woven sync between computers?",
    answer:
      "Yes, with a woven account, end-to-end encrypted. It syncs your Spaces and your first profile's bookmarks, passwords and open tabs, encrypted with 24 recovery words only your devices have. It uses woven's server unless you run your own, and needs no Google account.",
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
