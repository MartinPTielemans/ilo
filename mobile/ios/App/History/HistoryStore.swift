import Foundation
import SQLite3

actor HistoryStore {
  static let keeps: Duration? = nil

  nonisolated let file: URL

  private nonisolated let queue = DispatchSerialQueue(label: "app.ilo.history")
  nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }

  private var opened: Database?
  private var own: String?

  init(file: URL) {
    self.file = file
  }

  private func open() throws -> Database {
    if let opened { return opened }
    try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    let database = try Database(file: file)
    try database.script(
      """
      PRAGMA journal_mode = WAL;
      PRAGMA synchronous = NORMAL;
      PRAGMA secure_delete = ON;
      CREATE TABLE IF NOT EXISTS visits (
        url TEXT NOT NULL,
        title TEXT NOT NULL,
        time INTEGER NOT NULL,
        typed INTEGER NOT NULL,
        device TEXT NOT NULL,
        chunk,
        UNIQUE (device, time)
      );
      CREATE INDEX IF NOT EXISTS visits_by_time ON visits (time);
      CREATE INDEX IF NOT EXISTS visits_by_page ON visits (url, time);
      CREATE TABLE IF NOT EXISTS store (name TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
      """)
    try database.define("fold", foldForSearch)
    if let keeps = Self.keeps {
      let oldest = Visit.time(of: .now) - Int64(keeps.components.seconds) * 1_000_000
      try database.run("DELETE FROM visits WHERE time < ?1", [.number(oldest)])
    }
    opened = database
    return database
  }

  func device() throws -> String {
    if let own { return own }
    let database = try open()
    let made = Data((0..<16).map { _ in UInt8.random(in: .min ... .max) }).base64EncodedString()
    try database.run("INSERT INTO store (name, value) VALUES ('device', ?1) ON CONFLICT (name) DO NOTHING", [.text(made)])
    guard let kept = try database.rows("SELECT value FROM store WHERE name = 'device'", [], { $0.text(0) }).first else {
      throw Database.Failure(code: SQLITE_NOTFOUND)
    }
    own = kept
    return kept
  }

  @discardableResult
  func write(_ url: URL, title: String = "", at time: Int64, typed: Bool, by device: String? = nil) throws -> Bool {
    guard Visit.keeps(url) else { return false }
    let device = try device ?? self.device()
    return try open().run(
      "INSERT INTO visits (url, title, time, typed, device) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (device, time) DO NOTHING",
      [.text(url.absoluteString), .text(title), .number(time), .number(typed ? 1 : 0), .text(device)]) == 1
  }

  func retitle(_ time: Int64, to title: String) throws {
    try open().run(
      "UPDATE visits SET title = ?1 WHERE device = ?2 AND time = ?3 AND title <> ?1", [.text(title), .text(try device()), .number(time)])
  }

  func visits(before: Int64? = nil, limit: Int) throws -> [Visit] {
    try open().rows(
      "SELECT url, title, time, typed, device FROM visits WHERE time < ?1 ORDER BY time DESC LIMIT ?2",
      [.number(before ?? .max), .number(Int64(limit))], Self.visit
    ).compactMap(\.self)
  }

  func pages(before: Int64? = nil, limit: Int, calendar: Calendar = .current) throws -> [Visit] {
    let database = try open()
    var pages: [Visit] = []
    var before = before ?? .max
    while pages.count < limit {
      let newest = try database.rows("SELECT MAX(time) FROM visits WHERE time < ?1", [.number(before)]) { $0.number(0) }
      guard let newest = newest.first ?? nil, let day = calendar.dateInterval(of: .day, for: Date(timeIntervalSince1970: Double(newest) / 1_000_000))
      else { break }
      let start = Visit.time(of: day.start)
      pages += try database.rows(
        """
        SELECT url, title, time, typed, device FROM visits AS visit
        WHERE time >= ?1 AND time < ?2
          AND NOT EXISTS (SELECT 1 FROM visits WHERE url = visit.url AND time > visit.time AND time < ?3)
        ORDER BY time DESC LIMIT ?4
        """,
        [.number(start), .number(before), .number(Visit.time(of: day.end)), .number(Int64(limit - pages.count))], Self.visit
      ).compactMap(\.self)
      before = start
    }
    return pages
  }

  func search(_ text: String, limit: Int = 5) throws -> [Visit] {
    try Task.checkCancellation()
    let words = Visit.folded(text).split(whereSeparator: \.isWhitespace).prefix(8).map(String.init)
    guard !words.isEmpty else { return [] }
    let each = words.indices.map { "(instr(fold(title), ?\($0 + 1)) > 0 OR instr(fold(url), ?\($0 + 1)) > 0)" }
    return try open().rows(
      """
      SELECT url, title, MAX(time), typed, device FROM visits WHERE \(each.joined(separator: " AND "))
      GROUP BY url ORDER BY MAX(time) DESC LIMIT ?\(words.count + 1)
      """,
      words.map { .text($0) } + [.number(Int64(limit))], Self.visit
    ).compactMap(\.self)
  }

  private static func visit(_ row: Database.Row) -> Visit? {
    guard let url = URL(string: row.text(0)), let time = row.number(2) else { return nil }
    return Visit(url: url, title: row.text(1), time: time, typed: row.number(3) == 1, device: row.text(4))
  }

  @discardableResult func forget(_ url: URL) throws -> [Visit] {
    try forget("DELETE FROM visits WHERE url = ?1", [.text(url.absoluteString)])
  }

  @discardableResult func forget(_ range: Range<Date>) throws -> [Visit] {
    try forget(
      "DELETE FROM visits WHERE time >= ?1 AND time < ?2", [.number(Visit.time(of: range.lowerBound)), .number(Visit.time(of: range.upperBound))])
  }

  @discardableResult func forgetEverything() throws -> [Visit] {
    try forget("DELETE FROM visits", [])
  }

  private func forget(_ sql: String, _ values: [Database.Value]) throws -> [Visit] {
    let database = try open()
    let forgotten = try database.rows(sql + " RETURNING url, title, time, typed, device", values, Self.visit).compactMap(\.self)
    try database.script("PRAGMA wal_checkpoint(TRUNCATE);")
    return forgotten
  }

  func restore(_ visits: [Visit]) throws {
    let database = try open()
    try database.script("BEGIN")
    do {
      for visit in visits {
        try write(visit.url, title: visit.title, at: visit.time, typed: visit.typed, by: visit.device)
      }
      try database.script("COMMIT")
    } catch {
      try? database.script("ROLLBACK")
      throw error
    }
  }
}

private nonisolated func foldForSearch(_ context: OpaquePointer?, _ count: Int32, _ values: UnsafeMutablePointer<OpaquePointer?>?) {
  guard let value = values?[0], let start = sqlite3_value_text(value) else { return sqlite3_result_null(context) }
  let text = UnsafeBufferPointer(start: start, count: Int(sqlite3_value_bytes(value)))
  guard text.allSatisfy({ $0 < 0x80 }) else {
    return sqlite3_result_text(context, Visit.folded(String(decoding: text, as: UTF8.self)), -1, Database.copied)
  }
  let folded = text.map { (0x41...0x5A).contains($0) ? $0 | 0x20 : $0 }
  folded.withUnsafeBufferPointer { bytes in
    bytes.withMemoryRebound(to: CChar.self) { sqlite3_result_text(context, $0.baseAddress, Int32($0.count), Database.copied) }
  }
}
