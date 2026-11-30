#!/usr/bin/env python3

import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
READERS = ["app/check.sh", "app/check", "tools", ".github/workflows"]
RUNS = ["app/check.sh", "app/check/*.sh"]

STRING = re.compile(r'"((?:[^"\\]|\\.)*)"', re.S)
QUERIES = {"state", "layout", "screen", "order", "title", "pasteboard", "pip", "front", "stack",
           "menubar"}


def tracked(*paths):
    out = subprocess.run(["git", "ls-files", "-z", "--", *paths], cwd=ROOT, capture_output=True,
                         text=True, check=True)
    return [p for p in out.stdout.split("\0") if p]


def read(path):
    return (ROOT / path).read_text(errors="replace")


def run_lines(path):
    out, heredoc = [], None
    for line in read(path).split("\n"):
        if heredoc:
            out.append((line, ""))
            if line.strip() == heredoc:
                heredoc = None
            continue
        code = re.sub(r"'[^']*'|\"(?:[^\"\\]|\\.)*\"", "''", line)
        code = "" if code.lstrip().startswith("#") else re.split(r"\s#", code)[0]
        found = re.search(r"<<-?\s*'?(\w+)'?", code)
        if found:
            heredoc = found.group(1)
        out.append((line, code))
    return out


def bare_sleeps():
    found = []
    for path in tracked(*RUNS):
        lines, depth = run_lines(path), 0
        for n, (line, code) in enumerate(lines):
            for sleep in re.finditer(r"(^|[;&|(]|\bthen|\bdo|\belse)\s*sleep\s+[0-9$]", code):
                before = code[: sleep.start() + 1]
                looped = depth + len(re.findall(r"(?:^|[;\s])do(?=\s|$)", before)) - len(
                    re.findall(r"(?:^|[;\s])done\b", before))
                said = re.search(r"\s#", line) or (n and lines[n - 1][0].lstrip().startswith("#"))
                if looped <= 0 and not said:
                    found.append((path, n + 1, "a sleep with no word of what window it waits out: "
                                  "wait for the app's line, or say on its line or above it"))
            depth += len(re.findall(r"(?:^|[;\s])do(?=\s|$)", code))
            depth -= len(re.findall(r"(?:^|[;\s])done\b", code))
            depth = max(depth, 0)
    return found


def quiet_after_send():
    found = []
    for path in tracked(*RUNS):
        lines = run_lines(path)
        for n, (_, code) in enumerate(lines):
            if not re.search(r"(^|[;&|!(]|\bthen|\bif)\s*none_since\b", code):
                continue
            k = n - 1
            while k >= 0 and not lines[k][1].strip():
                k -= 1
            before = lines[k][1].split() if k >= 0 else []
            if before[:1] == ["send"] and before[1:2] and before[1] not in QUERIES:
                found.append((path, n + 1, "none_since straight after the input it's about: "
                              "expect a line that says the app handled it first"))
    return found


PLACE = re.compile(r"# check\.sh runs this at [0-9]+(, only when named)?\.")


def run_places():
    found = []
    others = {path: read(path) for path in tracked(*READERS)}
    for path in tracked(":(glob)app/check/*.sh"):
        lines = read(path).splitlines()
        said = [n for n, line in enumerate(lines) if line.startswith("# check.sh runs this")]
        if said:
            for n in said:
                if n != 0 or not PLACE.fullmatch(lines[n]):
                    found.append((path, n + 1, "a run's place is its first line, as \"# check.sh "
                                  "runs this at 120.\" or \"# check.sh runs this at 700, only when "
                                  "named.\", or check.sh never runs it"))
            continue
        name = "check/" + path.rsplit("/", 1)[1]
        if not any(name in text for other, text in others.items() if other != path):
            found.append((path, 1, "no first line \"# check.sh runs this at <n>.\", so check.sh "
                          "never runs it, and no other file names " + name + " to run it"))
    return found


OPENBOX = "app/check/openbox.xml"
DRIVE_KEY = re.compile(r"\b(?:key|keydown|keyonreturn)\s+([^\s\"'$;]+)((?:\s+(?:cmd|ctrl|alt|shift|again))+)")
KEYSYM = {"pageup": "prior", "pagedown": "next"}


def x11_chord(key, words):
    mods = set()
    for word in words:
        mods |= {"cmd": {"C"}, "ctrl": {"A"}, "alt": {"A"}, "shift": {"S"}}.get(word, set())
    if key == "tab" and "ctrl" in words and "cmd" not in words:
        mods = mods - {"A"} | {"C"} | ({"A"} if "alt" in words else set())
    return frozenset(mods), KEYSYM.get(key, key).lower()


def openbox_keys():
    binds = {}
    for name in re.findall(r'<keybind key="([^"]+)"', read(OPENBOX)):
        *mods, key = name.split("-")
        binds[(frozenset(mods), key.lower())] = name
    return binds


def windows_only(lines):
    inside, out = None, []
    for line, code in lines:
        indent = len(line) - len(line.lstrip())
        if inside is not None and indent == inside and re.match(r"\s*(else|elif|fi)\b", code):
            inside = None
        elif inside is None and re.fullmatch(r"\s*if windows; then\s*", code):
            out.append(True)
            inside = indent
            continue
        out.append(inside is not None)
    return out


def openbox_takes():
    found, binds = [], openbox_keys()
    for path in tracked(*RUNS):
        lines = run_lines(path)
        for n, ((line, code), windows) in enumerate(zip(lines, windows_only(lines))):
            if windows or not code.strip():
                continue
            for key in DRIVE_KEY.finditer(re.split(r"\s#", line)[0]):
                words = key.group(2).split()
                bind = binds.get(x11_chord(key.group(1), words))
                if bind:
                    found.append((path, n + 1, f"\"key {key.group(1)} {' '.join(words)}\" is X11's "
                                  f"{bind}, which {OPENBOX} binds, so under Xvfb Openbox takes it "
                                  "before the app: move the bind to Super there, as its others "
                                  "are. This reads openbox.xml alone; KWin's and sway's binds "
                                  "aren't checked"))
    return found



def dollar_before_choice():
    found = []
    for path in tracked(*RUNS):
        for n, (line, code) in enumerate(run_lines(path)):
            if code.strip() and re.search(r"\$\\\|", line):
                found.append((path, n + 1, "a \"$\" before \"\\|\": the Mac's grep, BSD's, reads it "
                              "as a dollar sign, so that half never matches there though GNU's "
                              "does on Linux. Keep the anchors outside the choice, as "
                              "\"^\\(A\\|B\\)$\""))
    return found


PRODUCT = ["app/src", "app/platform", "core"]
MAC_LAYER = ("app/platform/mac/", "core/platform/mac/")
MAC_FILE = re.compile(r"\.(swift|m|mm|metal)$")
OBJC_FROM_RUST = re.compile(r"msg_send!|\bobjc2?(?:_\w+)?::|\bcocoa::|\bclass!\(")
OBJC_IN_CPP = re.compile(r"^\s*(?:@interface|@implementation|@protocol|#import\s*<)")
MAC_CODE = {".rs": OBJC_FROM_RUST, ".cc": OBJC_IN_CPP, ".cpp": OBJC_IN_CPP, ".h": OBJC_IN_CPP}
MOVE_IT = ("CONTRIBUTING.md#portability keeps Swift, Objective-C and Metal in platform/mac/. "
           "Move this into "
           "app/platform/mac/ or core/platform/mac/, behind the host's interface that every OS "
           "implements")


def mac_outside_platform():
    found = []
    for path in tracked(*PRODUCT):
        if path.startswith(MAC_LAYER):
            continue
        if MAC_FILE.search(path):
            found.append((path, 1, f"a Swift, Objective-C or Metal file outside platform/mac/. "
                          f"{MOVE_IT}"))
            continue
        pattern = MAC_CODE.get(pathlib.PurePath(path).suffix)
        if not pattern:
            continue
        for n, line in enumerate(read(path).splitlines()):
            if not line.lstrip().startswith("//") and pattern.search(line):
                found.append((path, n + 1, f"Objective-C outside platform/mac/. {MOVE_IT}"))
    return found


ALWAYS = {
    "browser: [{}] {}",
    "browser: BROWSER_LOG names no area {}; the areas are {}",
    "browser: UI shown at {:.1} ms",
}
NOT_THE_APP = ("app/src/bridge.rs", "app/src/agents/bridge.rs", "app/src/ilo_command.rs",
               "app/src/preview.rs", "app/src/shell/swipe/model.rs")
RAW_WRITE = re.compile(r"\b(e?println|e?print)!\(|\bio::std(err|out)\(\)")
MACRO = re.compile(r"macro_rules!\s+log\s*\{(.*?)\n\}", re.S)


def is_test(path):
    return bool(re.search(r"(^|/)tests?(\.rs|/)|_tests\.rs$", path))


def quiet_log_lines():
    found = []
    lib = "app/src/lib.rs"
    bodies = MACRO.findall(read(lib))
    if not bodies or any("$crate::checked()" not in body or re.search(r"format|write", body)
                         for body in bodies):
        found.append((lib, 1, "log! writes or formats without testing checked() first, so every "
                      "launch writes lines that can name what the user browses (#3725). Write "
                      "through log_always! inside `if $crate::checked()`."))
    for path in tracked("app/src", "app/platform"):
        if not path.endswith(".rs") or is_test(path) or path in NOT_THE_APP or path == lib:
            continue
        text = read(path)
        for m in re.finditer(r"\blog_always!\(\s*\"((?:[^\"\\]|\\.)*)\"", text):
            if m.group(1) not in ALWAYS:
                n = text[:m.start()].count("\n") + 1
                found.append((path, n, f"log_always! writes {m.group(1)!r} in every launch, which "
                              "isn't one of ALWAYS in tools/check-lints.py. Use log!, which only the "
                              "checks' runs write, or add it to ALWAYS with why it holds nothing "
                              "of the user's."))
        for m in RAW_WRITE.finditer(text):
            line = text[:m.start()].count("\n")
            call = text[m.start():text.find(";", m.start())]
            if "{" in "".join(STRING.findall(call)) or "io::std" in m.group(0):
                found.append((path, line + 1, "a write to stderr or stdout that formats a value, "
                              "in every launch. Use log!, which only the checks' runs write (#3725)."))
    return found


FIXED = {
    ("app/platform/mac/host.mm", "overlay.name"),
    ("app/platform/mac/host.mm", "overlay->name"),
    ("app/platform/mac/host.mm", "each->name"),
    ("app/platform/windows/host.cc", "floating.name"),
    ("app/platform/windows/host.cc", "FloatingName(hwnd)"),
    ("app/platform/windows/host.cc", "kOverlayNames[index]"),
    ("app/platform/windows/host.cc", "kOverlayNames[overlay]"),
    ("app/platform/windows/host.cc",
     "browser: %s leaves the keyboard: its window is no longer in front", "name"),
    ("app/platform/windows/host.cc", "browser: %s takes the keyboard back from its window", "name"),
    ("app/platform/mac/menu_window.mm", "browser: menu window back on screen %s, taken off", "when"),
    ("app/platform/mac/host.mm", "ClassName(responder)"),
    ("app/platform/mac/host.mm", "ClassName(window)"),
    ("app/platform/mac/host.mm", "ClassName(window.firstResponder)"),
    ("app/platform/mac/host.mm", "ClassName(key.firstResponder)"),
    ("app/platform/mac/host.mm", "NSStringFromClass(to.class).UTF8String"),
    ("app/platform/mac/host.mm", "browser: exit on thread %llx %s, queue %s", "name"),
    ("app/platform/mac/host.mm", "dispatch_queue_get_label(DISPATCH_CURRENT_QUEUE_LABEL)"),
    ("app/platform/mac/host.mm", "browser: quit Apple Event from %d %s, reason %s", "why"),
    ("app/platform/mac/host.mm", "browser: little window %s", "how"),
    ("app/platform/windows/host.cc", "browser: %s window shown", "what"),
    ("app/platform/windows/host.cc", "browser: jump list refused at %s: 0x%08lx", "step"),
    ("app/platform/windows/updates.cc", "browser: no updates: %s", "off"),
    ("app/platform/windows/updates.cc", "browser: update %s: %s", "wrong"),
    ("app/platform/mac/host.mm", "g_settings.title.UTF8String"),
    ("app/platform/windows/host.cc", "Utf8(title).c_str()"),
    ("app/platform/mac/needs_you.mm", "NSApp.dockTile.badgeLabel.UTF8String"),
    ("app/platform/windows/host.cc", "std::to_string(count).c_str()"),
    ("app/platform/mac/needs_you.mm", "error.localizedDescription.UTF8String"),
    ("app/platform/windows/host.cc", "error.message().c_str()"),
    ("app/platform/mac/updates.mm", "error.domain"),
    ("app/platform/mac/updates.mm", "error.localizedDescription"),
    ('app/platform/mac/updates.mm', 'error.userInfo[@"SUNoUpdateFoundReason"]'),
    ('app/platform/mac/updates.mm', '[@" " stringByAppendingString:cause.description]'),
    ("app/platform/mac/updates.mm", "update %@ prewarmed in %.0f ms, %@", "outcome"),
    ("app/platform/mac/updates.mm", "update cycle ended: %@", "outcome"),
    ("app/platform/mac/updates.mm", "update %@ prewarmed in %.0f ms, %@", "version"),
    ("app/platform/mac/updates.mm", "update %@ signature checked in %.0f ms", "version"),
    ("app/platform/mac/updates.mm", "item.versionString"),
    ("app/platform/mac/updates.mm", "latest.versionString"),
    ("app/platform/mac/updates.mm", "update.versionString"),
    ("app/platform/mac/updates.mm", "update feed %@", "feed"),
    ("app/platform/mac/updates.mm", "update %@ notes %@", "first"),
    ("app/platform/mac/updates.mm", "the cookie key regranted to %@: %d", "signature"),
    ("app/platform/mac/updates.mm",
     '[NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleVersion"]'),
    ("app/platform/windows/updates.cc", "update.version.c_str()"),
    ("app/platform/windows/updates.cc", "browser: update: none newer than build %s", "APP_BUILD"),
    ("app/platform/windows/updates.cc", "browser: update feed %s", "url"),
    ("app/platform/windows/updates.cc", "url.c_str()"),
    ("app/platform/mac/updates.mm", "line.UTF8String"),
    ("app/platform/windows/host.cc", "browser: drive: can't write %s", "path"),
}
DRIVERS = ("app/platform/mac/drive.mm", "app/platform/windows/drive.cc")
HOST_PRINT = re.compile(r"\b(?:fprintf\s*\(\s*std(?:err|out)\s*,|printf\s*\(|NSLog\s*\(|"
                        r"Log\s*\(\s*\[NSString\s+stringWithFormat:|std::c(?:err|out)\b)")
SPECIFIER = re.compile(r"%(?:%|[-+ #0]*(\*|\d+)?(?:\.(\*|\d+))?(?:hh|h|ll|l|L|z|j|t|q)?"
                       r"([a-zA-Z@]))")
GATE = re.compile(r"(?<!!)(?<!! )\b(?:Checked\(\)|getenv\(\"BROWSER_(?:DRIVE|CHECK)\"\)|"
                  r"GetEnvironmentVariableW\(L\"BROWSER_(?:DRIVE|CHECK)\")")


def gated(condition):
    condition = re.sub(r"^(else\s+)?if\s*", "", condition.strip())
    depth, either = 0, False
    while condition.startswith("(") and split_top(condition, 1, len(condition), "") == [
            len(condition) - 1]:
        condition = condition[1:-1].strip()
    for i, c in enumerate(condition):
        depth += (c in "([") - (c in ")]")
        either |= depth == 0 and condition.startswith("||", i)
    return bool(GATE.search(condition)) and not either


def blank(text, strings=True):
    out, i, n = [], 0, len(text)
    while i < n:
        if text.startswith("//", i) or text.startswith("/*", i):
            j = text.find("\n" if text[i + 1] == "/" else "*/", i)
            j = n if j < 0 else j + (0 if text[i + 1] == "/" else 2)
        elif text[i] in "\"'":
            j = i + 1
            while j < n and text[j] not in (text[i], "\n"):
                j += 2 if text[j] == "\\" else 1
            if not strings:
                out.append(text[i:j + 1])
                i = j + 1
                continue
            out.append(text[i] + " " * (j - i - 1) + text[i:j + 1][-1:])
            i = j + 1
            continue
        else:
            out.append(text[i])
            i += 1
            continue
        out.append(re.sub(r"[^\n]", " ", text[i:j]))
        i = j
    return "".join(out)


def split_top(code, start, end, at):
    depth, out = 0, []
    for i in range(start, end):
        c = code[i]
        if c in ")]}" and depth == 0:
            return out + [i]
        depth += (c in "([{") - (c in ")]}")
        if depth == 0 and c in at and "::" not in code[i - 1:i + 2]:
            out.append(i)
    return out


def unfixed(path, form, text, code, start, end):
    while start < end and text[start].isspace():
        start += 1
    while end > start and text[end - 1].isspace():
        end -= 1
    expr = " ".join(text[start:end].split())
    key = (path, form, expr) if re.fullmatch(r"[A-Za-z_]\w*", expr) else (path, expr)
    if re.fullmatch(r'@?"(?:[^"\\]|\\.)*"(\s*@?"(?:[^"\\]|\\.)*")*', expr) or key in FIXED:
        return None
    asks = split_top(code, start, end, "?")
    colons = split_top(code, asks[0] + 1, end, ":") if asks else []
    if not colons:
        return expr
    q, colon = asks[0], colons[0]
    first = (start, q) if colon == q + 1 else (q + 1, colon)
    checked_only = colon != q + 1 and gated(text[start:q])
    return ((None if checked_only else unfixed(path, form, text, code, *first)) or
            unfixed(path, form, text, code, colon + 1, end))


def quiet_host_lines():
    found = []
    for path in tracked("app/platform"):
        if not path.endswith((".cc", ".mm", ".h", ".cpp", ".m", ".c")) or path in DRIVERS:
            continue
        text = read(path)
        code, gates = blank(text), blank(text, strings=False)
        opened = []
        prints = {m.start(): m for m in HOST_PRINT.finditer(code)}
        for i, c in enumerate(code):
            if c in "{}":
                if c == "}":
                    opened = opened[:-1]
                    continue
                k = max(code.rfind(";", 0, i), code.rfind("{", 0, i), code.rfind("}", 0, i))
                opened.append(" ".join(gates[k + 1:i].split()))
                continue
            m = prints.get(i)
            if not m:
                continue
            k = max(code.rfind(";", 0, i), code.rfind("{", 0, i), code.rfind("}", 0, i))
            around = opened + [" ".join(gates[k + 1:i].split())]
            if any(re.match(r"(else\s+)?if\b", s) and gated(s) for s in around):
                continue
            if m.group(0).startswith("std::c"):
                found.append((path, text.count("\n", 0, i) + 1, "a stream to stderr or stdout "
                              "in every launch, which this rule can't read (#3776). Write with "
                              "fprintf, under `if (Checked())` if it names a value of the user's."))
                continue
            *commas, end = split_top(code, m.end(), len(code), ",")
            args = list(zip([m.end()] + [c + 1 for c in commas], commas + [end]))
            form = "".join(re.findall(r'"((?:[^"\\]|\\.)*)"', text[slice(*args[0])]))
            form = form.removesuffix("\\n")
            strings, at = [], 1
            for s in SPECIFIER.finditer(form):
                if s.group(0) == "%%":
                    continue
                at += (s.group(1) == "*") + (s.group(2) == "*")
                if s.group(3) in "s@S" and at < len(args):
                    strings.append(args[at])
                at += 1
            for value in strings:
                expr = unfixed(path, form, text, code, *value)
                if expr:
                    line = text.count("\n", 0, i) + 1
                    found.append((path, line, f"a print that writes {expr} in every launch, which "
                                  "can name what the user browses or types (#3776). Put it under "
                                  "`if (Checked())`, or add it to FIXED in tools/check-lints.py "
                                  f"with why it names nothing of the user's, a bare name with its "
                                  f"format {form!r}."))
    return found


def main():
    found = (bare_sleeps() + quiet_after_send() + run_places() +
             openbox_takes() + dollar_before_choice() +
             mac_outside_platform() + quiet_log_lines() + quiet_host_lines())
    for path, line, message in found:
        print(f"::error file={path},line={line}::{message}")
    print(f"{len(found)} found")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
