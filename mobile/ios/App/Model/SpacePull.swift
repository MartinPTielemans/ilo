import CoreGraphics

nonisolated enum SpacePull {
  enum Axis: Equatable {
    case up
    case sideways
    case down
  }

  static let slop: CGFloat = 10
  static let flick: CGFloat = 500

  static func axis(of translation: CGSize) -> Axis? {
    guard max(abs(translation.width), abs(translation.height)) >= slop else { return nil }
    if abs(translation.width) >= abs(translation.height) { return .sideways }
    return translation.height < 0 ? .up : .down
  }

  struct Path: Equatable {
    let slope: CGFloat
    let bend: CGFloat
    let turn: CGFloat
    let reach: CGFloat

    static let pace: CGFloat = 180

    init(full: CGRect, card: CGRect) {
      let small = full.width > 0 ? min(1, card.width / full.width) : 1
      let shrink = 1 - small
      let cut = small > 0 ? max(0, full.height - card.height / small) : 0
      slope = cut + full.height * shrink - (card.minY - full.minY)
      bend = cut * shrink
      turn = bend > 0.001 ? min(1, max(0, (slope - Self.pace) / (2 * bend))) : (slope >= Self.pace ? 1 : 0)
      reach = slope * turn - bend * turn * turn
    }

    var length: CGFloat {
      reach + (1 - turn) * Self.pace
    }

    func away(at distance: CGFloat) -> CGFloat {
      guard distance > 0 else { return 0 }
      guard distance < reach else { return min(1, turn + (distance - reach) / Self.pace) }
      guard bend > 0.001 else { return distance / slope }
      return (slope - (max(0, slope * slope - 4 * bend * distance)).squareRoot()) / (2 * bend)
    }

    func distance(at away: CGFloat) -> CGFloat {
      let away = min(1, max(0, away))
      return away <= turn ? slope * away - bend * away * away : reach + (away - turn) * Self.pace
    }

  }

  static func lands(progress: CGFloat, velocity: CGFloat) -> Bool {
    if velocity < -flick { return true }
    if velocity > flick { return false }
    return progress < 0.5
  }
}
