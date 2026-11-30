import json
import sys

events = json.load(open(sys.argv[1], encoding="utf-8"))
events = events["traceEvents"] if isinstance(events, dict) else events
begins = {}
for event in events:
    if event.get("name") != "TabSwitching::Latency":
        continue
    if event.get("ph") == "b":
        measurement = event.get("args", {}).get("tab_switch_measurement", {})
        begins[event.get("id")] = (event["ts"], "NOT_LOADED" in measurement.get("tab_state", ""),
                                   measurement.get("result") == "RESULT_INCOMPLETE")
    elif event.get("ph") == "e" and event.get("id") in begins:
        begin, not_loaded, incomplete = begins.pop(event.get("id"))
        if not not_loaded:
            print("incomplete" if incomplete else (event["ts"] - begin) / 1000)
