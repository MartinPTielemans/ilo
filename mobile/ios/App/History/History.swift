import Foundation

final class History {
  let store: HistoryStore
  private var last: Task<Void, Never>?
  private var latest: Int64 = 0

  init(store: HistoryStore) {
    self.store = store
  }

  func visited(_ url: URL, title: String = "", typed: Bool, at date: Date = .now) -> Int64 {
    let time = max(Visit.time(of: date), latest + 1)
    latest = time
    tell { try await $0.write(url, title: title, at: time, typed: typed) }
    return time
  }

  func titled(_ visit: Int64, _ title: String) {
    guard !title.isEmpty else { return }
    tell { try await $0.retitle(visit, to: title) }
  }

  func settled() async {
    await last?.value
  }

  private func tell(_ change: @escaping @Sendable (HistoryStore) async throws -> Void) {
    last = Task { [last, store] in
      await last?.value
      try? await change(store)
    }
  }
}
