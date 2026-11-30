import Foundation

nonisolated struct TypedText: Codable, Equatable, Sendable {
  struct Field: Codable, Equatable, Sendable {
    var key: String
    var value: String
    var was: String
  }

  var url: URL
  var fields: [Field]
}

nonisolated struct Unsent: Equatable, Sendable {
  enum Cause: Sendable {
    case leaves
    case reload
  }

  enum Change: Equatable, Sendable {
    case keep(TypedText)
    case forget
  }

  private(set) var held: TypedText?
  private var next: Bool?
  private var asked: Cause?
  private var leaving = false

  init(held: TypedText? = nil) {
    self.held = held
  }

  var holdsText: Bool {
    held != nil
  }

  mutating func typed(_ text: TypedText, on page: URL?) -> Change? {
    guard text.url == page else { return nil }
    if text.fields.isEmpty {
      guard held != nil else { return nil }
      held = nil
      return .forget
    }
    guard held != text else { return nil }
    held = text
    return .keep(text)
  }

  mutating func load(entered: Bool) {
    next = entered
  }

  mutating func ask(_ cause: Cause) {
    asked = cause
  }

  mutating func start() {
    leaving =
      if let next {
        next
      } else {
        asked == .leaves
      }
    next = nil
    asked = nil
  }

  mutating func redirect() {
    asked = nil
  }

  mutating func commit() -> Change? {
    defer { leaving = false }
    guard leaving, held != nil else { return nil }
    held = nil
    return .forget
  }

  func restores(at url: URL?) -> [TypedText.Field]? {
    guard let held, held.url == url else { return nil }
    return held.fields
  }
}
