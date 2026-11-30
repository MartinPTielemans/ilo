nonisolated struct BarRest: Equatable, Sendable {
  private var owed = false
  private var moving = false

  mutating func changed() {
    owed = true
    moving = true
  }

  mutating func rested() {
    moving = false
  }

  mutating func fits(scrolling: Bool) -> Bool {
    guard owed, !moving, !scrolling else { return false }
    owed = false
    return true
  }
}
