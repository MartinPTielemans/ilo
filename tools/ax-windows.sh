#!/bin/sh
set -e
[ $# -eq 1 ] || { echo "usage: $0 <pid>" >&2; exit 2; }
PID="$1" swift - <<'SWIFT'
import ApplicationServices
import CoreGraphics
import Foundation

let pid = Int32(ProcessInfo.processInfo.environment["PID"]!)!

print("window server, front first:")
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
  as? [[String: Any]] ?? []
for info in list where info[kCGWindowOwnerPID as String] as? Int32 == pid {
  let bounds = info[kCGWindowBounds as String] as? [String: Double] ?? [:]
  print(String(format: "  %@ level %@ alpha %@ at %.0f,%.0f %.0fx%.0f",
               "\(info[kCGWindowNumber as String] ?? "?")", "\(info[kCGWindowLayer as String] ?? "?")",
               "\(info[kCGWindowAlpha as String] ?? "?")", bounds["X"] ?? 0, bounds["Y"] ?? 0,
               bounds["Width"] ?? 0, bounds["Height"] ?? 0))
}

guard AXIsProcessTrusted() else {
  print("accessibility: skipped, this terminal doesn't have the Accessibility permission")
  exit(0)
}
let app = AXUIElementCreateApplication(pid)
func value(_ element: AXUIElement, _ attribute: String) -> AnyObject? {
  var result: AnyObject?
  return AXUIElementCopyAttributeValue(element, attribute as CFString, &result) == .success
    ? result : nil
}
func describe(_ element: AnyObject?) -> String {
  guard let element, CFGetTypeID(element) == AXUIElementGetTypeID() else { return "none" }
  let window = element as! AXUIElement
  var origin = CGPoint.zero, size = CGSize.zero
  if let position = value(window, kAXPositionAttribute) {
    AXValueGetValue(position as! AXValue, .cgPoint, &origin)
  }
  if let extent = value(window, kAXSizeAttribute) {
    AXValueGetValue(extent as! AXValue, .cgSize, &size)
  }
  return String(format: "%@/%@ \"%@\" at %.0f,%.0f %.0fx%.0f",
                value(window, kAXRoleAttribute) as? String ?? "?",
                value(window, kAXSubroleAttribute) as? String ?? "-",
                value(window, kAXTitleAttribute) as? String ?? "", origin.x, origin.y,
                size.width, size.height)
}
print("AXFocusedWindow: \(describe(value(app, kAXFocusedWindowAttribute)))")
print("AXMainWindow: \(describe(value(app, kAXMainWindowAttribute)))")
print("AXWindows:")
for window in value(app, kAXWindowsAttribute) as? [AXUIElement] ?? [] {
  print("  \(describe(window))")
}
SWIFT
