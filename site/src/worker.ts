import { FACES_SHOWN } from "./github";

interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
  GH_TOKEN?: string;
}

interface Context {
  waitUntil(promise: Promise<unknown>): void;
}

export type Numbers = { stars: number; contributors: number; faces: string[] };

const REPO = "tielemans-dev/woven";
const NUMBERS = "/github.json";
const FACE = /^\/github\/faces\/([A-Za-z0-9-]{1,39})$/;

const kept = () => (caches as unknown as { default: Cache }).default;
const stale = { "cache-control": "no-store" };

async function numbers(origin: string, env: Env, context: Context): Promise<Response> {
  const key = new Request(origin + NUMBERS);
  const known = await kept().match(key);
  if (known) return known;
  const headers = {
    accept: "application/vnd.github+json",
    "user-agent": "woven-site",
    ...(env.GH_TOKEN ? { authorization: `Bearer ${env.GH_TOKEN}` } : {}),
  };
  const ask = async (path: string) => {
    const answer = await fetch(`https://api.github.com/repos/${REPO}${path}`, { headers });
    if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
    return answer.json();
  };
  try {
    const [repo, people] = (await Promise.all([ask(""), ask("/contributors?per_page=100")])) as [
      { stargazers_count: number },
      { login: string; type: string }[],
    ];
    const logins = people.filter((one) => one.type === "User").map((one) => one.login);
    if (!logins.length) throw new Error("GitHub listed no contributors");
    const body: Numbers = {
      stars: repo.stargazers_count,
      contributors: logins.length,
      faces: logins.slice(0, FACES_SHOWN),
    };
    const answer = Response.json(body, { headers: { "cache-control": "public, max-age=600" } });
    context.waitUntil(kept().put(key, answer.clone()));
    return answer;
  } catch {
    return new Response(null, { status: 503, headers: stale });
  }
}

async function face(request: Request, login: string, env: Env, context: Context) {
  const known = await kept().match(request);
  if (known) return known;
  const list = await numbers(new URL(request.url).origin, env, context);
  const shown = list.ok ? ((await list.json()) as Numbers).faces : [];
  if (!shown.includes(login)) return new Response(null, { status: 404, headers: stale });
  const picture = await fetch(`https://github.com/${login}.png?size=96`, {
    headers: { "user-agent": "woven-site" },
  });
  const type = picture.headers.get("content-type") ?? "";
  if (!picture.ok || !type.startsWith("image/"))
    return new Response(null, { status: 503, headers: stale });
  const answer = new Response(picture.body, {
    headers: { "content-type": type, "cache-control": "public, max-age=86400" },
  });
  context.waitUntil(kept().put(request, answer.clone()));
  return answer;
}

export default {
  async fetch(request: Request, env: Env, context: Context): Promise<Response> {
    const url = new URL(request.url);
    if (url.pathname === "/ilo" || url.pathname === "/ilo/")
      return Response.redirect(`${url.origin}/`, 301);
    if (request.method === "GET" && url.pathname === NUMBERS)
      return numbers(url.origin, env, context);
    const login = request.method === "GET" ? url.pathname.match(FACE)?.[1] : undefined;
    if (login) return face(new Request(url.origin + url.pathname), login, env, context);
    return env.ASSETS.fetch(request);
  },
};
