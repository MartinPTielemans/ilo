import Observation
import UIKit
import WebKit

nonisolated struct Download: Identifiable, Codable, Equatable, Sendable {
  enum State: Codable, Equatable, Sendable {
    case running
    case stopped
    case failed(String)
    case done
  }

  let id: UUID
  var name: String
  var source: URL?
  var started: Date
  var size: Int64?
  var state: State

  var canRetry: Bool {
    switch state {
    case .stopped, .failed: source != nil
    case .running, .done: false
    }
  }
}

nonisolated enum DownloadMark: Equatable, Sendable {
  case none
  case running(Double?)
  case tick
  case waiting
  case trouble
}

@Observable
final class Downloads: NSObject {
  private(set) var list: [Download] = []
  private(set) var received: [UUID: Int64] = [:]
  private(set) var news = false
  private(set) var ticking = false
  private(set) var ended = 0
  private(set) var troubled = false

  @ObservationIgnored let folder: URL
  @ObservationIgnored private let record: URL
  @ObservationIgnored private let parts: URL
  @ObservationIgnored private var flights: [ObjectIdentifier: Flight] = [:]
  @ObservationIgnored private var copies: [ObjectIdentifier: Copy] = [:]
  @ObservationIgnored private var requests: [UUID: URLRequest] = [:]
  @ObservationIgnored private var unlisted: Set<UUID> = []
  @ObservationIgnored private var loading: Task<Void, Never>?
  @ObservationIgnored private var writing: Task<Void, Never>?
  @ObservationIgnored private var grace = UIBackgroundTaskIdentifier.invalid
  @ObservationIgnored private lazy var asker = WKWebView(frame: .zero, configuration: WKWebViewConfiguration())

  private struct Flight {
    let download: WKDownload
    let id: UUID
    var asks: ((String) async -> Bool)?
    var listed = true
    var renames = false
    var hands: ((URL?) -> Void)?
    var handed: URL?
    var watch: NSKeyValueObservation?
  }

  init(
    folder: URL = URL.documentsDirectory,
    record: URL = URL.applicationSupportDirectory.appending(path: "Downloads/list.json"),
    parts: URL = URL.temporaryDirectory.appending(path: "Downloading", directoryHint: .isDirectory)
  ) {
    self.folder = folder
    self.record = record
    self.parts = parts
    super.init()
    loading = Task {
      let read = await Self.read(record, clearing: parts)
      let rows = read.map { row in
        var row = row
        if row.state == .running { row.state = .failed("Interrupted") }
        return row
      }
      list.insert(contentsOf: rows, at: 0)
      if rows != read {
        news = true
        troubled = true
        write()
      }
    }
  }

  func settled() async {
    await loading?.value
    await writing?.value
  }

  var running: Int {
    list.count { $0.state == .running }
  }

  var fraction: Double? {
    var got: Int64 = 0
    var whole: Int64 = 0
    for row in list where row.state == .running {
      guard let size = row.size, size > 0 else { return nil }
      got += received[row.id] ?? 0
      whole += size
    }
    return whole > 0 ? min(1, Double(got) / Double(whole)) : nil
  }

  var mark: DownloadMark {
    if running > 0 { return .running(fraction) }
    if ticking { return .tick }
    if !news { return .none }
    return troubled ? .trouble : .waiting
  }

  func file(of row: Download) -> URL {
    folder.appending(path: row.name)
  }

  func take(_ download: WKDownload, listed: Bool = true, asks: ((String) async -> Bool)? = nil, hands: ((URL?) -> Void)? = nil) {
    flights[ObjectIdentifier(download)] = Flight(download: download, id: UUID(), asks: asks, listed: listed, hands: hands)
    download.delegate = self
  }

  func save(_ url: URL, from webView: WKWebView, listed: Bool = true) {
    let last = url.lastPathComponent
    let row = Download(
      id: UUID(), name: free(Self.clean(last.isEmpty || last == "/" ? Site.name(of: url) : last)), source: listed ? url : nil,
      started: .now,
      state: .running)
    list.append(row)
    if !listed { unlisted.insert(row.id) }
    news = true
    write()
    start(URLRequest(url: url), for: row.id, from: webView, renames: true, listed: listed)
  }

  func retry(_ id: UUID) {
    guard let index = list.firstIndex(where: { $0.id == id }), list[index].canRetry,
      let request = requests[id] ?? list[index].source.map({ URLRequest(url: $0) })
    else { return }
    var row = list.remove(at: index)
    row.state = .running
    row.started = .now
    list.append(row)
    news = true
    write()
    start(request, for: id, from: asker, renames: false, listed: !unlisted.contains(id))
  }

  private func start(_ request: URLRequest, for id: UUID, from webView: WKWebView, renames: Bool, listed: Bool) {
    if listed { requests[id] = request }
    Task {
      let download = await webView.startDownload(using: request)
      guard list.contains(where: { $0.id == id && $0.state == .running }) else {
        _ = await download.cancel()
        return
      }
      flights[ObjectIdentifier(download)] = Flight(download: download, id: id, listed: listed, renames: renames)
      download.delegate = self
    }
  }

  func stop(_ id: UUID) {
    guard let index = list.firstIndex(where: { $0.id == id }), list[index].state == .running else { return }
    list[index].state = .stopped
    received[id] = nil
    land(id)
    write()
    rest()
  }

  func delete(_ id: UUID) {
    guard let index = list.firstIndex(where: { $0.id == id }) else { return }
    let row = list.remove(at: index)
    if row.state == .done { try? FileManager.default.removeItem(at: file(of: row)) }
    received[id] = nil
    requests[id] = nil
    unlisted.remove(id)
    land(id)
    write()
    rest()
  }

  func looked() {
    news = false
    troubled = false
  }

  func prune() {
    let gone = list.filter { $0.state == .done && !FileManager.default.fileExists(atPath: file(of: $0).path) }
    guard !gone.isEmpty else { return }
    list.removeAll { gone.contains($0) }
    write()
  }

  private func land(_ id: UUID) {
    guard let key = flights.first(where: { $0.value.id == id })?.key, let flight = flights.removeValue(forKey: key) else { return }
    let part = parts.appending(path: id.uuidString, directoryHint: .isDirectory)
    flight.download.cancel { _ in try? FileManager.default.removeItem(at: part) }
  }

  func copy(of url: URL, from webView: WKWebView) async -> URL? {
    let download = await webView.startDownload(using: URLRequest(url: url))
    let key = ObjectIdentifier(download)
    return await withCheckedContinuation { continuation in
      let copy = Copy(download: download, folder: place()) { [weak self] file in
        self?.copies[key] = nil
        continuation.resume(returning: file)
      }
      copies[key] = copy
      download.delegate = copy
    }
  }

  private func place() -> URL {
    parts.appending(path: "copies/\(UUID().uuidString)", directoryHint: .isDirectory)
  }

  func discard(_ copy: URL?) {
    guard let place = copy?.deletingLastPathComponent(), copy?.isFileURL == true,
      place.deletingLastPathComponent().standardizedFileURL.path == parts.appending(path: "copies").standardizedFileURL.path
    else { return }
    try? FileManager.default.removeItem(at: place)
  }

  func keep(_ copy: URL, listed: Bool = true) {
    var row = Download(id: UUID(), name: free(copy.lastPathComponent), source: nil, started: .now, state: .done)
    defer { discard(copy) }
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      try FileManager.default.moveItem(at: copy, to: file(of: row))
    } catch {
      return
    }
    row.size = (try? file(of: row).resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init)
    list.append(row)
    if !listed { unlisted.insert(row.id) }
    news = true
    tick()
    write()
  }

  private func outgrew(_ key: ObjectIdentifier) {
    guard let flight = flights.removeValue(forKey: key) else { return }
    let copy = flight.handed
    flight.download.cancel { [weak self] _ in self?.discard(copy) }
    flight.hands?(nil)
  }

  func leftScreen() {
    guard running > 0, grace == .invalid else { return }
    grace = UIApplication.shared.beginBackgroundTask(withName: "downloads") { [weak self] in self?.endGrace() }
  }

  func cameBack() {
    endGrace()
  }

  private func endGrace() {
    guard grace != .invalid else { return }
    UIApplication.shared.endBackgroundTask(grace)
    grace = .invalid
  }

  private func rest() {
    if running == 0 { endGrace() }
  }

  private func free(_ name: String, for id: UUID? = nil) -> String {
    let coming = Set(list.filter { $0.state == .running && $0.id != id }.map(\.name))
    let taken = { (name: String) in coming.contains(name) || FileManager.default.fileExists(atPath: self.folder.appending(path: name).path) }
    guard taken(name) else { return name }
    let whole = name as NSString
    let stem = whole.deletingPathExtension
    let kind = whole.pathExtension
    var count = 2
    while true {
      let next = kind.isEmpty ? "\(stem) \(count)" : "\(stem) \(count).\(kind)"
      if !taken(next) { return next }
      count += 1
    }
  }

  nonisolated static func clean(_ suggested: String) -> String {
    var name = String(suggested.unicodeScalars.filter { !CharacterSet.controlCharacters.contains($0) })
      .replacingOccurrences(of: "/", with: "-")
      .replacingOccurrences(of: ":", with: "-")
      .trimmingCharacters(in: .whitespaces)
    while name.hasPrefix(".") { name.removeFirst() }
    let whole = name as NSString
    if whole.deletingPathExtension.count > 120 {
      let kind = whole.pathExtension
      name = String(whole.deletingPathExtension.prefix(120)) + (kind.isEmpty ? "" : ".\(kind)")
    }
    return name.isEmpty ? "file" : name
  }

  nonisolated static func reason(_ error: any Error) -> String {
    let error = error as NSError
    if error.domain == NSURLErrorDomain {
      switch error.code {
      case NSURLErrorNotConnectedToInternet, NSURLErrorDataNotAllowed, NSURLErrorInternationalRoamingOff: return "No connection"
      case NSURLErrorNetworkConnectionLost: return "Lost connection"
      case NSURLErrorTimedOut: return "Timed out"
      case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed, NSURLErrorCannotConnectToHost: return "Site not reached"
      default: break
      }
    }
    let full = (error.domain == NSPOSIXErrorDomain && error.code == Int(ENOSPC)) || (error.domain == NSCocoaErrorDomain && error.code == NSFileWriteOutOfSpaceError)
    return full ? "No room on the phone" : "Didn't finish"
  }

  private func write() {
    let kept = list.filter { !unlisted.contains($0.id) }
    let file = record
    let before = writing
    writing = Task.detached(priority: .utility) {
      await before?.value
      try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try? JSONEncoder().encode(kept).write(to: file, options: .atomic)
    }
  }

  @concurrent
  nonisolated private static func read(_ file: URL, clearing parts: URL) async -> [Download] {
    try? FileManager.default.removeItem(at: parts)
    guard let data = try? Data(contentsOf: file) else { return [] }
    return (try? JSONDecoder().decode([Download].self, from: data)) ?? []
  }

  nonisolated private static func onMain(_ work: @escaping @MainActor @Sendable () -> Void) {
    if Thread.isMainThread {
      MainActor.assumeIsolated(work)
    } else {
      Task { @MainActor in work() }
    }
  }

  private func came(_ got: Int64, of whole: Int64, for id: UUID) {
    guard let index = list.firstIndex(where: { $0.id == id }), list[index].state == .running else { return }
    if whole > 0, list[index].size != whole { list[index].size = whole }
    let step = max((list[index].size ?? 0) / 200, 16_384)
    if got - (received[id] ?? 0) >= step || got == whole { received[id] = got }
  }

  private func tick() {
    ended += 1
    ticking = true
    let turn = ended
    Task {
      try? await Task.sleep(for: Ring.tick)
      if turn == ended { ticking = false }
    }
  }
}

extension Downloads: WKDownloadDelegate {
  func download(_ download: WKDownload, decideDestinationUsing response: URLResponse, suggestedFilename: String) async -> URL? {
    let key = ObjectIdentifier(download)
    guard var flight = flights[key] else { return nil }
    if flight.hands != nil, let kind = Handed(type: response.mimeType, name: suggestedFilename), response.expectedContentLength <= Handed.most {
      await loading?.value
      guard flights[key] != nil else { return nil }
      let place = place()
      try? FileManager.default.createDirectory(at: place, withIntermediateDirectories: true)
      let copy = place.appending(path: kind.named(Self.clean(suggestedFilename)))
      flight.handed = copy
      flight.watch = download.progress.observe(\.completedUnitCount) { [weak self] progress, _ in
        guard progress.completedUnitCount > Handed.most else { return }
        Self.onMain { self?.outgrew(key) }
      }
      flights[key] = flight
      return copy
    }
    if let asks = flight.asks {
      flight.asks = nil
      flights[key] = flight
      guard await asks(suggestedFilename) else {
        flights[key] = nil
        return nil
      }
    }
    await loading?.value
    guard flights[key] != nil else { return nil }
    let id = flight.id
    let size = response.expectedContentLength > 0 ? response.expectedContentLength : nil
    let name: String
    if let index = list.firstIndex(where: { $0.id == id }) {
      if flight.renames { list[index].name = free(Self.clean(suggestedFilename), for: id) }
      if let size { list[index].size = size }
      name = list[index].name
    } else {
      let source =
        flight.listed ? download.originalRequest?.url.flatMap { ["http", "https"].contains($0.scheme?.lowercased()) ? $0 : nil } : nil
      name = free(Self.clean(suggestedFilename))
      list.append(Download(id: id, name: name, source: source, started: .now, size: size, state: .running))
      if !flight.listed { unlisted.insert(id) }
      if let request = download.originalRequest, source != nil { requests[id] = request }
    }
    let part = parts.appending(path: id.uuidString, directoryHint: .isDirectory)
    try? FileManager.default.removeItem(at: part)
    try? FileManager.default.createDirectory(at: part, withIntermediateDirectories: true)
    flight.watch = download.progress.observe(\.completedUnitCount) { [weak self] progress, _ in
      let got = progress.completedUnitCount
      let whole = progress.totalUnitCount
      Self.onMain { self?.came(got, of: whole, for: id) }
    }
    flights[key] = flight
    news = true
    write()
    return part.appending(path: name)
  }

  func downloadDidFinish(_ download: WKDownload) {
    guard let flight = flights.removeValue(forKey: ObjectIdentifier(download)) else { return }
    if let copy = flight.handed {
      flight.hands?(copy)
      return
    }
    guard let index = list.firstIndex(where: { $0.id == flight.id }) else { return }
    var row = list[index]
    let part = parts.appending(path: row.id.uuidString, directoryHint: .isDirectory)
    let written = part.appending(path: row.name)
    row.name = free(row.name, for: row.id)
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      try FileManager.default.moveItem(at: written, to: file(of: row))
      row.size = (try? file(of: row).resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? row.size
      row.state = .done
    } catch {
      row.state = .failed(Self.reason(error))
      troubled = true
    }
    try? FileManager.default.removeItem(at: part)
    list[index] = row
    received[row.id] = nil
    if row.state == .done {
      requests[row.id] = nil
      tick()
    }
    news = true
    write()
    rest()
  }

  func download(_ download: WKDownload, didFailWithError error: any Error, resumeData: Data?) {
    guard let flight = flights.removeValue(forKey: ObjectIdentifier(download)) else { return }
    if let copy = flight.handed {
      discard(copy)
      flight.hands?(nil)
      return
    }
    try? FileManager.default.removeItem(at: parts.appending(path: flight.id.uuidString, directoryHint: .isDirectory))
    guard let index = list.firstIndex(where: { $0.id == flight.id }), list[index].state == .running else { return }
    list[index].state = .failed(Self.reason(error))
    received[flight.id] = nil
    news = true
    troubled = true
    write()
    rest()
  }
}

private final class Copy: NSObject, WKDownloadDelegate {
  private let download: WKDownload
  private let folder: URL
  private var file: URL?
  private var done: ((URL?) -> Void)?

  init(download: WKDownload, folder: URL, done: @escaping (URL?) -> Void) {
    self.download = download
    self.folder = folder
    self.done = done
  }

  func download(_ download: WKDownload, decideDestinationUsing response: URLResponse, suggestedFilename: String) async -> URL? {
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    file = folder.appending(path: Downloads.clean(suggestedFilename))
    return file
  }

  func downloadDidFinish(_ download: WKDownload) {
    finish(file)
  }

  func download(_ download: WKDownload, didFailWithError error: any Error, resumeData: Data?) {
    try? FileManager.default.removeItem(at: folder)
    finish(nil)
  }

  private func finish(_ file: URL?) {
    let done = done
    self.done = nil
    done?(file)
  }
}

extension Download {
  nonisolated static func amount(_ got: Int64?, of whole: Int64?) -> String {
    let style = ByteCountFormatStyle(style: .file)
    guard let got else { return whole.map { $0.formatted(style) } ?? "" }
    guard let whole, whole > 0 else { return got.formatted(style) }
    let unit: (Double, String) = whole >= 1_000_000_000 ? (1e9, "GB") : whole >= 1_000_000 ? (1e6, "MB") : (1e3, "KB")
    let number = { (bytes: Int64) in
      let value = Double(bytes) / unit.0
      return value.formatted(.number.precision(.fractionLength(unit.1 == "GB" ? 1 : 0)))
    }
    return "\(number(got)) of \(number(whole)) \(unit.1)"
  }

  nonisolated static func day(of date: Date, now: Date, calendar: Calendar = .current) -> String {
    let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)).day ?? 0
    if days <= 0 { return "Today" }
    if days == 1 { return "Yesterday" }
    var style = Date.FormatStyle(calendar: calendar, timeZone: calendar.timeZone)
    if let locale = calendar.locale { style = style.locale(locale) }
    if days < 7 { return date.formatted(style.weekday(.wide)) }
    let sameYear = calendar.component(.year, from: date) == calendar.component(.year, from: now)
    return date.formatted(sameYear ? style.day().month(.abbreviated) : style.day().month(.abbreviated).year())
  }

  nonisolated static func byDay(_ list: [Download], now: Date, calendar: Calendar = .current) -> [(day: String, rows: [Download])] {
    var days: [(day: String, rows: [Download])] = []
    for row in list.sorted(by: { $0.started < $1.started }) {
      let day = day(of: row.started, now: now, calendar: calendar)
      if days.last?.day == day {
        days[days.count - 1].rows.append(row)
      } else {
        days.append((day, [row]))
      }
    }
    return days
  }
}
