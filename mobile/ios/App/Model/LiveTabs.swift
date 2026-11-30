nonisolated struct LiveTabs: Sendable {
  let limit: Int
  private(set) var ids: [String] = []

  init(limit: Int) {
    self.limit = limit
  }

  mutating func show(_ id: String, keeping: Set<String> = [], holding: Set<String> = []) -> [String] {
    ids.removeAll { $0 == id }
    ids.insert(id, at: 0)
    var evicted: [String] = []
    while ids.count > limit {
      let free = { (other: String) in other != id && !keeping.contains(other) }
      guard let last = ids.lastIndex(where: { free($0) && !holding.contains($0) }) ?? ids.lastIndex(where: free) else { break }
      evicted.append(ids.remove(at: last))
    }
    return evicted
  }

  mutating func remove(_ id: String) {
    ids.removeAll { $0 == id }
  }

  mutating func rename(_ id: String, to new: String) {
    guard let index = ids.firstIndex(of: id) else { return }
    ids[index] = new
  }
}
