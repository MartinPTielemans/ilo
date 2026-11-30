import CoreGraphics
import Foundation

let arguments = CommandLine.arguments
guard arguments.count == 3, let width = Int(arguments[1]), let height = Int(arguments[2]) else {
  print("usage: swift display-mode.swift <width> <height>")
  exit(2)
}
let display = CGMainDisplayID()
let options = [kCGDisplayShowDuplicateLowResolutionModes: kCFBooleanTrue] as CFDictionary
let modes = (CGDisplayCopyAllDisplayModes(display, options) as? [CGDisplayMode]) ?? []
guard
  let mode = modes.first(where: {
    $0.width == width && $0.height == height && $0.isUsableForDesktopGUI()
  })
else {
  let sizes = modes.filter { $0.isUsableForDesktopGUI() }.map { "\($0.width)x\($0.height)" }
  print("::error::The main display has no \(width) by \(height) mode, only \(sizes.joined(separator: " "))")
  exit(1)
}
var config: CGDisplayConfigRef?
guard CGBeginDisplayConfiguration(&config) == .success,
  CGConfigureDisplayWithDisplayMode(config, display, mode, nil) == .success,
  CGCompleteDisplayConfiguration(config, .permanently) == .success
else {
  print("::error::CoreGraphics didn't set the main display to \(width) by \(height)")
  exit(1)
}
let bounds = CGDisplayBounds(display)
guard Int(bounds.width) == width && Int(bounds.height) == height else {
  print("::error::The main display is \(Int(bounds.width)) by \(Int(bounds.height)) after setting \(width) by \(height)")
  exit(1)
}
print("The main display is \(width) by \(height).")
