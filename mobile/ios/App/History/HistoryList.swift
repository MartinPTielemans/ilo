import Foundation
import Observation

nonisolated extension Visit: Identifiable {
  struct Name: Hashable, Sendable {
    let device: String
    let time: Int64
  }

  var id: Name { Name(device: device, time: time) }

  var label: String {
    title.isEmpty ? Site.name(of: url) : title
  }
}

nonisolated struct HistoryDay: Identifiable, Equatable, Sendable {
  let start: Date
  var pages: [Visit]

  var id: Date { start }

  static func days(of pages: [Visit], calendar: Calendar) -> [HistoryDay] {
    var days: [HistoryDay] = []
    for page in pages.reversed() {
      let start = calendar.startOfDay(for: page.date)
      if days.last?.start == start {
        days[days.count - 1].pages.append(page)
      } else {
        days.append(HistoryDay(start: start, pages: [page]))
      }
    }
    return days
  }
}

nonisolated enum HistoryWords {
  static func heading(_ day: Date, now: Date, calendar: Calendar, locale: Locale = .current) -> String {
    if let near = near(day, now: now, calendar: calendar) { return near }
    let style = style(calendar, locale).weekday(.wide).day().month(.wide)
    return day.formatted(sameYear(day, now, calendar) ? style : style.year())
  }

  static func day(_ day: Date, now: Date, calendar: Calendar, locale: Locale = .current) -> String {
    if let near = near(day, now: now, calendar: calendar) { return near }
    let style = style(calendar, locale)
    if let week = calendar.date(byAdding: .day, value: -6, to: calendar.startOfDay(for: now)), day >= week, day <= now {
      return day.formatted(style.weekday(.abbreviated))
    }
    let date = style.day().month(.abbreviated)
    return day.formatted(sameYear(day, now, calendar) ? date : date.year())
  }

  static func time(_ date: Date, calendar: Calendar, locale: Locale = .current) -> String {
    date.formatted(style(calendar, locale).hour().minute())
  }

  private static func near(_ day: Date, now: Date, calendar: Calendar) -> String? {
    if calendar.isDate(day, inSameDayAs: now) { return "Today" }
    if let yesterday = calendar.date(byAdding: .day, value: -1, to: now), calendar.isDate(day, inSameDayAs: yesterday) { return "Yesterday" }
    return nil
  }

  private static func sameYear(_ day: Date, _ now: Date, _ calendar: Calendar) -> Bool {
    calendar.component(.year, from: day) == calendar.component(.year, from: now)
  }

  private static func style(_ calendar: Calendar, _ locale: Locale) -> Date.FormatStyle {
    Date.FormatStyle(locale: locale, calendar: calendar, timeZone: calendar.timeZone)
  }
}

nonisolated enum HistorySpan: CaseIterable, Sendable {
  case lastHour, today, todayAndYesterday

  var title: String {
    switch self {
    case .lastHour: "The last hour"
    case .today: "Today"
    case .todayAndYesterday: "Today and yesterday"
    }
  }

  func range(now: Date, calendar: Calendar) -> Range<Date> {
    let today = calendar.startOfDay(for: now)
    let start =
      switch self {
      case .lastHour: now.addingTimeInterval(-3600)
      case .today: today
      case .todayAndYesterday: calendar.date(byAdding: .day, value: -1, to: today) ?? today
      }
    return start..<Date.distantFuture
  }
}

@Observable
final class HistoryList {
  static let lot = 80
  static let mostFound = 200

  struct Kept: Equatable {
    var pages = 0
    var days = 0
  }

  struct Forgotten: Identifiable {
    let id = UUID()
    fileprivate let visits: [Visit]
  }

  private(set) var days: [HistoryDay] = []
  private(set) var kept = Kept()
  private(set) var loaded = false
  private(set) var forgotten: Forgotten?
  private(set) var changes = 0
  var query = "" {
    didSet { if query != oldValue { seek() } }
  }

  private var pages: [Visit] = []
  private var found: [Visit]?
  @ObservationIgnored private var more = true
  @ObservationIgnored private var readingOlder = false

  @ObservationIgnored private let history: History
  @ObservationIgnored private let calendar: Calendar
  @ObservationIgnored private let undoLasts: Duration
  @ObservationIgnored private var last: Task<Void, Never>?
  @ObservationIgnored private var seeking: Task<Void, Never>?
  @ObservationIgnored private var expiry: Task<Void, Never>?

  init(history: History, calendar: Calendar = .autoupdatingCurrent, undoLasts: Duration = .seconds(5)) {
    self.history = history
    self.calendar = calendar
    self.undoLasts = undoLasts
  }

  var nothingKept: Bool { loaded && pages.isEmpty }

  private var words: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

  func open() {
    then { await self.read(Self.lot) }
  }

  func older() {
    guard loaded, more, !readingOlder, words.isEmpty, let oldest = pages.last else { return }
    readingOlder = true
    then {
      await self.history.settled()
      let next = (try? await self.history.store.pages(before: oldest.time, limit: Self.lot, calendar: self.calendar)) ?? []
      if self.pages.last?.id == oldest.id {
        self.pages += next
        self.more = next.count == Self.lot
        self.show()
      }
      self.readingOlder = false
    }
  }

  private func read(_ limit: Int) async {
    await history.settled()
    let rows = (try? await history.store.pages(limit: limit, calendar: calendar)) ?? []
    pages = rows
    more = rows.count == limit
    loaded = true
    if !words.isEmpty { found = try? await history.store.search(words, limit: Self.mostFound) }
    show()
  }

  private func refresh() async {
    await read(max(Self.lot, pages.count))
    changes += 1
  }

  private func seek() {
    seeking?.cancel()
    let words = words
    guard !words.isEmpty else {
      found = nil
      return show()
    }
    seeking = Task {
      let rows = try? await self.history.store.search(words, limit: Self.mostFound)
      guard let rows, !Task.isCancelled, words == self.words else { return }
      self.found = rows
      self.show()
    }
  }

  private func show() {
    let all = HistoryDay.days(of: pages, calendar: calendar)
    kept = Kept(pages: pages.count, days: all.count)
    days = found.map { HistoryDay.days(of: $0, calendar: calendar) } ?? all
  }

  func forget(_ page: Visit) {
    drop { $0.url == page.url }
    forgetting { try await $0.forget(page.url) }
  }

  func forget(_ span: HistorySpan, now: Date = .now) {
    let range = span.range(now: now, calendar: calendar)
    forgetting { try await $0.forget(range) }
  }

  func forgetEverything() {
    drop { _ in true }
    forgetting { try await $0.forgetEverything() }
  }

  func undo() {
    guard let forgotten else { return }
    self.forgotten = nil
    expiry?.cancel()
    then {
      try? await self.history.store.restore(forgotten.visits)
      await self.refresh()
    }
  }

  private func drop(_ gone: (Visit) -> Bool) {
    pages.removeAll(where: gone)
    found?.removeAll(where: gone)
    changes += 1
    show()
  }

  private func forgetting(_ forget: @escaping @Sendable (HistoryStore) async throws -> [Visit]) {
    then {
      await self.history.settled()
      let gone = (try? await forget(self.history.store)) ?? []
      await self.refresh()
      if !gone.isEmpty { self.hold(gone) }
    }
  }

  private func hold(_ visits: [Visit]) {
    let held = Forgotten(visits: visits)
    forgotten = held
    expiry?.cancel()
    expiry = Task {
      try? await Task.sleep(for: self.undoLasts)
      if !Task.isCancelled, self.forgotten?.id == held.id { self.forgotten = nil }
    }
  }

  private func then(_ step: @escaping () async -> Void) {
    last = Task { [last] in
      await last?.value
      await step()
    }
  }

  func settled() async {
    await seeking?.value
    await last?.value
  }

  func undoOver() async {
    await expiry?.value
  }
}
