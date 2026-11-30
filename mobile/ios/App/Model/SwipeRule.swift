import CoreGraphics
import Foundation

nonisolated enum SwipeRule {
  enum Direction: Equatable, Sendable {
    case back, forward
  }

  enum Page: Equatable, Sendable {
    case silent
    case free
    case taken
  }

  struct Touch: Equatable, Sendable {
    var enabled = true
    var page = Page.silent
    var fingers = 1
    var start: CGFloat
    var width: CGFloat
    var held: TimeInterval
    var velocity: CGVector
    var canGoBack: Bool
    var canGoForward: Bool
    var pansSideways = false
  }

  static let edge: CGFloat = 24
  static let longestRest: TimeInterval = 0.3

  static func direction(of touch: Touch) -> Direction? {
    guard touch.enabled, touch.page == .free, touch.fingers == 1, !touch.pansSideways else { return nil }
    guard touch.start > edge, touch.start < touch.width - edge, touch.held < longestRest else { return nil }
    guard abs(touch.velocity.dx) > abs(touch.velocity.dy) * 2 else { return nil }
    if touch.velocity.dx > 0 { return touch.canGoBack ? .back : nil }
    return touch.canGoForward ? .forward : nil
  }

  static func travel(_ translation: CGFloat, _ direction: Direction) -> CGFloat {
    direction == .back ? max(translation, 0) : min(translation, 0)
  }

  static func completes(_ direction: Direction, translation: CGFloat, velocity: CGFloat, width: CGFloat) -> Bool {
    let sign: CGFloat = direction == .back ? 1 : -1
    return (translation + velocity * 0.2) * sign > width * 0.4 && velocity * sign > -80
  }
}
