import Foundation
import IloSync
import Observation

nonisolated enum ArchiveAfter: Double, CaseIterable, Identifiable, Sendable {
  case hours12 = 43_200
  case hours24 = 86_400
  case days7 = 604_800
  case days30 = 2_592_000
  case never = -1

  var id: Double { rawValue }

  var title: String {
    switch self {
    case .hours12: "12 hours"
    case .hours24: "24 hours"
    case .days7: "7 days"
    case .days30: "30 days"
    case .never: "Never"
    }
  }

  var interval: TimeInterval? {
    self == .never ? nil : rawValue
  }
}

nonisolated struct ArchivedTab: Codable, Identifiable, Equatable, Sendable {
  var id = UUID()
  var url: URL
  var title: String
  var space: String
  var date: Date
  var node: String?

  var label: String {
    title.isEmpty ? Site.name(of: url) : title
  }

  var word: String {
    node == nil ? "Closed" : "Unseen"
  }
}

nonisolated struct ArchiveDay: Identifiable, Equatable, Sendable {
  let start: Date
  var tabs: [ArchivedTab]

  var id: Date { start }

  static func days(of tabs: [ArchivedTab], calendar: Calendar) -> [ArchiveDay] {
    var days: [ArchiveDay] = []
    for tab in tabs.reversed() {
      let start = calendar.startOfDay(for: tab.date)
      if days.last?.start == start {
        days[days.count - 1].tabs.append(tab)
      } else {
        days.append(ArchiveDay(start: start, tabs: [tab]))
      }
    }
    return days
  }
}

@Observable
final class Archive {
  nonisolated static let keptFor: TimeInterval = 30 * 24 * 3600
  nonisolated static let most = 500

  struct Forgotten: Identifiable {
    let id = UUID()
    fileprivate let tabs: [ArchivedTab]
  }

  private(set) var tabs: [ArchivedTab] = []
  private(set) var forgotten: Forgotten?

  @ObservationIgnored private let file: URL
  @ObservationIgnored private let undoLasts: Duration
  @ObservationIgnored private var loading: Task<Void, Never>?
  @ObservationIgnored private var writing: Task<Void, Never>?
  @ObservationIgnored private var expiry: Task<Void, Never>?

  init(file: URL = URL.applicationSupportDirectory.appending(path: "Archive/list.json"), undoLasts: Duration = .seconds(5)) {
    self.file = file
    self.undoLasts = undoLasts
    loading = Task {
      let read = await Self.read(file)
      let kept = tabs
      tabs = kept + read
      if !kept.isEmpty { write() }
    }
  }

  nonisolated static func keeps(_ url: URL?) -> Bool {
    url.map(Visit.keeps) ?? false
  }

  @discardableResult func keep(_ node: SyncedNode, at date: Date = .now) -> Bool {
    guard node.kind == .today, let url = node.url, Self.keeps(url) else { return false }
    tabs.removeAll { $0.node == node.id }
    tabs.insert(ArchivedTab(url: url, title: node.title, space: node.space, date: date), at: 0)
    prune(now: date)
    write()
    return true
  }

  @discardableResult func follow(_ due: [SyncedNode], closed: (ArchivedTab) -> Bool, at date: Date = .now) -> [String] {
    var new = Dictionary(due.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
    var kept: [ArchivedTab] = []
    for var tab in tabs {
      if let id = tab.node {
        if let node = new.removeValue(forKey: id) {
          tab.url = node.url ?? tab.url
          tab.title = node.title
          tab.space = node.space
        } else if closed(tab) {
          tab.node = nil
          tab.date = date
        } else {
          continue
        }
      }
      kept.append(tab)
    }
    let added = due.compactMap { node in
      new[node.id].flatMap(\.url).map { ArchivedTab(url: $0, title: node.title, space: node.space, date: date, node: node.id) }
    }
    kept = (added + kept).sorted { $0.date > $1.date }
    if kept != tabs {
      tabs = kept
      write()
    }
    return added.compactMap(\.node)
  }

  func left(_ left: [ArchivedTab], closed: (ArchivedTab) -> Bool, at date: Date = .now) {
    let gone = Set(left.map(\.id))
    var kept: [ArchivedTab] = []
    for var tab in tabs {
      if gone.contains(tab.id), tab.node != nil {
        guard closed(tab) else { continue }
        tab.node = nil
        tab.date = date
      }
      kept.append(tab)
    }
    kept.sort { $0.date > $1.date }
    guard kept != tabs else { return }
    tabs = kept
    write()
  }

  func back(_ node: String) {
    guard tabs.contains(where: { $0.node == node }) else { return }
    tabs.removeAll { $0.node == node }
    write()
  }

  var hasClosed: Bool {
    tabs.contains { $0.node == nil }
  }

  func take(_ tab: ArchivedTab) -> Bool {
    guard let index = tabs.firstIndex(where: { $0.id == tab.id }) else { return false }
    tabs.remove(at: index)
    write()
    return true
  }

  func found(_ words: String) -> [ArchivedTab] {
    let words = Visit.folded(words).split(whereSeparator: \.isWhitespace)
    guard !words.isEmpty else { return tabs }
    return tabs.filter { tab in
      let text = Visit.folded(tab.title + " " + tab.url.absoluteString)
      return words.allSatisfy { text.contains($0) }
    }
  }

  func forget(_ tab: ArchivedTab) {
    forget { $0.id == tab.id }
  }

  func forgetClosed() {
    forget { $0.node == nil }
  }

  func undo() {
    guard let forgotten else { return }
    self.forgotten = nil
    expiry?.cancel()
    tabs = (tabs + forgotten.tabs).sorted { $0.date > $1.date }
    write()
  }

  private func forget(_ gone: (ArchivedTab) -> Bool) {
    let held = Forgotten(tabs: tabs.filter(gone))
    guard !held.tabs.isEmpty else { return }
    tabs.removeAll(where: gone)
    write()
    forgotten = held
    expiry?.cancel()
    expiry = Task {
      try? await Task.sleep(for: undoLasts)
      if !Task.isCancelled, forgotten?.id == held.id { forgotten = nil }
    }
  }

  func prune(now: Date = .now) {
    let oldest = now.addingTimeInterval(-Self.keptFor)
    var closed = 0
    let kept = tabs.filter { tab in
      guard tab.node == nil else { return true }
      guard tab.date >= oldest, closed < Self.most else { return false }
      closed += 1
      return true
    }
    guard kept.count != tabs.count else { return }
    tabs = kept
    write()
  }

  func loaded() async {
    await loading?.value
  }

  func written() async {
    await loading?.value
    await writing?.value
  }

  private func write() {
    let kept = tabs
    let file = file
    let before = writing
    writing = Task.detached(priority: .utility) {
      await before?.value
      try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try? JSONEncoder().encode(kept).write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }
  }

  @concurrent
  nonisolated private static func read(_ file: URL) async -> [ArchivedTab] {
    guard let data = try? Data(contentsOf: file) else { return [] }
    return (try? JSONDecoder().decode([ArchivedTab].self, from: data)) ?? []
  }
}
