import CoreGraphics

nonisolated struct BarShrink: Equatable, Sendable {
  static let slack: CGFloat = 24

  private(set) var shrunk = false
  private var tucked = false
  private var turn: CGFloat = 0

  mutating func scrolled(to offset: CGFloat, of range: CGFloat, freed: CGFloat, byUser: Bool) {
    let whole = range + (shrunk ? freed : 0)
    guard whole > freed * 2, offset > 0 else {
      if !tucked { grow(at: offset) }
      return
    }
    let at = min(offset, max(range, 0))
    guard byUser else {
      turn = at
      return
    }
    if shrunk {
      turn = min(max(turn, at), max(range, 0))
      if turn - at > Self.slack { grow(at: at) }
    } else {
      turn = min(turn, at)
      if at - turn > Self.slack {
        shrunk = true
        turn = at
      }
    }
  }

  mutating func grow(at offset: CGFloat = 0) {
    shrunk = false
    tucked = false
    turn = max(offset, 0)
  }

  mutating func tuck(at offset: CGFloat) {
    shrunk = true
    tucked = true
    turn = max(offset, 0)
  }

  static func tucks(progress: CGFloat, velocity: CGFloat) -> Bool {
    if velocity > SpacePull.flick { return true }
    if velocity < -SpacePull.flick { return false }
    return progress >= 0.5
  }
}
