import atexit
import json
import os
import re
import sys
import time

CASES = 10


def fail(why):
    sys.stderr.write(f"cases: {why}\n")
    sys.exit(1)


url = sys.argv[1]
pending = b""
next_id = 10000


def send(message):
    os.write(sys.stdout.fileno(), (json.dumps(message) + "\n").encode())


atexit.register(send, {"jsonrpc": "2.0", "id": "cases-done", "method": "ping"})


def read_answer():
    global pending
    while b"\n" not in pending:
        chunk = os.read(sys.stdin.fileno(), 65536)
        if not chunk:
            fail("the connection closed")
        pending += chunk
    line, pending = pending.split(b"\n", 1)
    return json.loads(line)


def turn(calls, errors=False):
    global next_id
    ids = []
    for tool, arguments in calls:
        next_id += 1
        ids.append(next_id)
        send({
            "jsonrpc": "2.0", "id": next_id, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments},
        })
    answers = {}
    while len(answers) < len(ids):
        answer = read_answer()
        answers[answer.get("id")] = answer
    texts = []
    for (tool, arguments), id in zip(calls, ids):
        result = answers[id]["result"]
        text = result["content"][0].get("text", "")
        if result["isError"] and not errors:
            fail(f"{tool} {json.dumps(arguments)} answered: {text}")
        texts.append(text)
    return texts


def ref(outline, role, name):
    found = re.search(rf'- {role} "{re.escape(name)}" \[(e\d+)\]', outline)
    return found and found.group(1)


started = time.monotonic()
turns = calls = 0


def timed(name, step, errors=False):
    global turns, calls
    began = time.monotonic()
    texts = turn(step, errors)
    turns += 1
    calls += len(step)
    print(f"cases: turn {turns} {name}, {len(step)} calls, {time.monotonic() - began:.1f} s",
          file=sys.stderr, flush=True)
    return texts


opened = timed("open", [("open_tab", {"url": f"{url}?n={n}"}) for n in range(1, CASES + 1)])
tabs = []
for text in opened:
    tab = re.match(r"Opened tab (\d+)\.", text)
    if not tab:
        fail(f"open_tab answered: {text[:200]}")
    tabs.append(int(tab.group(1)))
outlines = timed("wait for the form", [
    ("run_steps", {"tab": tab, "steps": [{"action": "wait", "text": "Ready"},
                                         {"action": "snapshot"}]})
    for tab in tabs
])
picks = [ref(outline, "button", "Open") for outline in outlines]
if not all(picks):
    fail(f"a case had no status button: {outlines[picks.index(None)][:400]}")
outlines = timed("open the status", [
    ("click", {"tab": tab, "ref": pick}) for tab, pick in zip(tabs, picks)
])
options = [ref(outline, "option", "Closed") for outline in outlines]
if not all(options):
    outlines = timed("wait for the list", [
        ("run_steps", {"tab": tab, "steps": [{"action": "wait", "text": "Closed"},
                                             {"action": "snapshot"}]})
        for tab, option in zip(tabs, options) if not option
    ], errors=True)
    looked = iter(outlines)
    options = [option or ref(next(looked), "option", "Closed") for option in options]
if not all(options):
    fail("a case's status list didn't open in its tab: it drew no frame, or closed as it lost focus")
outlines = timed("choose Closed", [
    ("click", {"tab": tab, "ref": option}) for tab, option in zip(tabs, options)
])
saves = [ref(outline, "button", "Save") for outline in outlines]
if not all(saves):
    fail(f"a case had no Save button: {outlines[saves.index(None)][:400]}")
timed("save", [("click", {"tab": tab, "ref": save}) for tab, save in zip(tabs, saves)])
timed("wait for Saved", [
    ("run_steps", {"tab": tab, "steps": [{"action": "wait", "text": "Saved Closed"}]})
    for tab in tabs
])
took = time.monotonic() - started
turn([("close_tab", {"tab": tab}) for tab in tabs])
print(f"cases: {CASES} cases in {turns} turns of {calls} calls, {took:.1f} s", file=sys.stderr,
      flush=True)
