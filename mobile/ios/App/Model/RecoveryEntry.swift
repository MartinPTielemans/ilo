nonisolated struct RecoveryEntry: Sendable {
  static let count = 24

  let words: [String]
  let partial: String?

  init(_ text: String) {
    words = text.lowercased().split { !$0.isLetter }.map(String.init)
    partial = text.last.map(\.isLetter) == true ? words.last : nil
  }

  func entered(_ lookup: (String) -> [String]) -> Int {
    words.count { lookup($0).contains($0) }
  }

  func unknown(_ lookup: (String) -> [String]) -> String? {
    let finished = partial == nil ? words : Array(words.dropLast())
    if let wrong = finished.first(where: { !lookup($0).contains($0) }) { return wrong }
    if let partial, lookup(partial).isEmpty { return partial }
    return nil
  }

  func suggestions(_ lookup: (String) -> [String]) -> [String] {
    guard let partial else { return [] }
    let found = lookup(partial)
    return found == [partial] ? [] : Array(found.prefix(8))
  }

  func accepting(_ word: String) -> String {
    ((partial == nil ? words : Array(words.dropLast())) + [word]).joined(separator: " ") + " "
  }
}
