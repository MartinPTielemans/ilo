import Foundation

nonisolated struct NavigationWrites {
  enum Cause {
    case link, form, backForward, reload
    case other
  }

  struct Write: Equatable {
    var url: URL
    var title: String
  }

  private enum Next { case entered, own }

  private var next: Next?
  private var asked: Bool?
  private var touched = false
  private var loading = false
  private var users = false
  private var waiting = false

  mutating func touch() {
    touched = true
  }

  mutating func enter() {
    next = .entered
  }

  mutating func own() {
    next = .own
  }

  mutating func ask(_ cause: Cause) {
    asked =
      switch cause {
      case .link, .form, .backForward: true
      case .other: touched
      case .reload: false
      }
  }

  mutating func start() {
    users =
      switch next {
      case .entered: true
      case .own: false
      case nil: asked ?? false
      }
    next = nil
    asked = nil
    loading = true
  }

  mutating func redirect() {
    asked = nil
  }

  @discardableResult mutating func fail() -> Bool {
    defer { users = false }
    loading = false
    return users
  }

  mutating func commit() {
    if users { waiting = true }
    users = false
    loading = false
    touched = false
  }

  mutating func move() {
    if !loading, touched { waiting = true }
  }

  mutating func settle(url: URL?, title: String, finished: Bool) -> Write? {
    guard waiting, !loading, let url, !title.isEmpty || finished else { return nil }
    waiting = false
    return Write(url: url, title: title.isEmpty ? Site.name(of: url) : title)
  }
}
