import json
import re
import sys

browser, trace_path, rows_path = sys.argv[1:4]
log_path = sys.argv[4] if len(sys.argv) > 4 else None
events = json.load(open(trace_path, encoding="utf-8"))
events = events["traceEvents"] if isinstance(events, dict) else events

stamp = re.compile(r"^(\S+) shown (\d+) \d+$")
marks = {}
begins = {}
spans = []
for event in events:
    name = event.get("name", "")
    if "blink.user_timing" in event.get("cat", "") and stamp.match(name):
        found = stamp.match(name)
        marks.setdefault((found.group(1), found.group(2)), event["ts"])
    elif name == "TabSwitching::Latency":
        if event.get("ph") == "b":
            measurement = event.get("args", {}).get("tab_switch_measurement", {})
            begins[event.get("id")] = (event["ts"], measurement.get("tab_state", "-"),
                                       measurement.get("result", ""))
        elif event.get("ph") == "e" and event.get("id") in begins:
            begin, state, result = begins.pop(event.get("id"))
            if result == "RESULT_INCOMPLETE":
                state += " incomplete"
            spans.append((begin, state, (event["ts"] - begin) / 1000))
spans.sort()

step_line = re.compile(r"^browser: drive \d+: ")
log = open(log_path, encoding="utf-8", errors="replace").read().splitlines() if log_path else []


def after(step, pattern):
    if step == "-":
        return "-"
    inside = False
    for line in log:
        if step_line.match(line):
            if inside:
                break
            inside = line.startswith("browser: drive %s: " % step)
            continue
        found = inside and re.match(pattern, line)
        if found:
            return found.group(1)
    return "-"


def hold(step):
    if step == "-":
        return "-"
    start = next((i for i, line in enumerate(log) if line.startswith("browser: drive %s: " % step)),
                 None)
    if start is None:
        return "-"
    held = None
    for i in range(start + 1, len(log)):
        if step_line.match(log[i]):
            break
        if log[i] == "browser: switch keeps the page it left":
            held = i
            break
    if held is None:
        return "-"
    for line in log[held + 1:]:
        if line == "browser: switch keeps the page it left":
            return "merged"
        found = re.match(r"^browser: switch let the page it left go after ([0-9.]+) ms$", line)
        if found:
            return found.group(1)
        if line == "browser: switch let the page it left go at the limit":
            return "limit"
    return "merged"


rows = [line.split() for line in open(rows_path, encoding="utf-8") if line.strip()]
missing = []
previous = None
taken = 0
for kind, step, page, count, key, shown in rows:
    span = None
    if marks:
        mark = marks.get((page, count))
        if mark is not None:
            span = next((s for s in spans if (previous is None or s[0] > previous) and s[0] <= mark),
                        None)
            previous = mark
    elif taken < len(spans):
        span, taken = spans[taken], taken + 1
    if span is None and kind == "loaded":
        missing.append("%s shown %s" % (page, count))
    state, ms = (span[1], "%.1f" % span[2]) if span else ("-", "-")
    selected = after(step, r"^browser: selected \d+ in ([0-9.]+) ms$")
    let_go = hold(step)
    print("\t".join([browser, kind, page, count, key, shown, state, ms, selected, let_go]))
for switch in missing:
    print("no TabSwitching::Latency span for the switch to %s" % switch, file=sys.stderr)
sys.exit(1 if missing else 0)
