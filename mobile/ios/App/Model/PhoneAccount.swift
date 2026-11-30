import Foundation
import IloSync
import Observation

nonisolated struct PhoneTabs: Codable, Equatable, Sendable {
  struct Tab: Codable, Equatable, Sendable {
    var id: String
    var url: URL
    var title: String
    var seen: Date?
  }

  var today: [Tab] = []
  var pinned: [Tab] = []

  var isEmpty: Bool { today.isEmpty && pinned.isEmpty }
}

@Observable
final class PhoneAccount: IloAccount {
  nonisolated static let space = SyncedSpace(id: "phone", name: "ilo")

  @ObservationIgnored private let account: any IloAccount
  @ObservationIgnored private let file: URL
  private var tabs: PhoneTabs
  private(set) var showsAccount: Bool
  @ObservationIgnored private var moves: [String: String] = [:]
  @ObservationIgnored var joined: (([String: String]) -> Void)? {
    didSet { tell() }
  }

  init(account: any IloAccount, directory: URL) {
    self.account = account
    file = directory.appending(path: "tabs.json")
    try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    var kept = (try? Data(contentsOf: file)).flatMap { try? JSONDecoder().decode(PhoneTabs.self, from: $0) } ?? PhoneTabs()
    let unseen = kept.today.indices.filter { kept.today[$0].seen == nil }
    let now = Date.now
    for index in unseen { kept.today[index].seen = now }
    tabs = kept
    showsAccount = account.phase == .ready && !account.spaces.isEmpty
    if !unseen.isEmpty { save() }
    if showsAccount { join() }
    watch()
  }

  var accountPhase: AccountPhase { account.phase }
  var accountProblem: String? { account.problem }
  var standardServer: URL { type(of: account).defaultServer }
  var listsEveryTab: Bool { showsAccount ? account.phase == .ready : account.phase == .signedOut }

  func words(startingWith prefix: String) -> [String] {
    type(of: account).recoveryWords(startingWith: prefix)
  }

  var phase: AccountPhase { .ready }
  var email: String { account.email }
  var server: URL { account.server }
  var isSyncing: Bool { account.isSyncing }
  var pairing: PairingState { account.pairing }
  var problem: String? { showsAccount || account.phase == .signedOut ? account.problem : nil }

  var spaces: [SyncedSpace] { showsAccount ? account.spaces : [Self.space] }

  func pinned(in space: String, folder: String?) -> [SyncedNode] {
    if showsAccount { return account.pinned(in: space, folder: folder) }
    return folder == nil ? tabs.pinned.map { node($0, .pin) } : []
  }

  func today(in space: String) -> [SyncedNode] {
    showsAccount ? account.today(in: space) : tabs.today.map { node($0, .today) }
  }

  func node(_ id: String) -> SyncedNode? {
    if showsAccount { return account.node(id) }
    return tabs.today.first { $0.id == id }.map { node($0, .today) } ?? tabs.pinned.first { $0.id == id }.map { node($0, .pin) }
  }

  func isOnlyHere(_ id: String) -> Bool {
    showsAccount ? account.isOnlyHere(id) : tabs.today.contains { $0.id == id }
  }

  static var defaultServer: URL { Account.defaultServer }
  nonisolated static func recoveryWords(startingWith prefix: String) -> [String] {
    Account.recoveryWords(startingWith: prefix)
  }

  func beginSignIn(server: URL) -> SignInPage {
    account.beginSignIn(server: server)
  }

  func finishSignIn(redirect: URL) async throws {
    try await account.finishSignIn(redirect: redirect)
    follow()
  }

  func enterRecoveryWords(_ words: String) async throws {
    try await account.enterRecoveryWords(words)
    follow()
  }

  func requestPairing() async {
    await account.requestPairing()
    follow()
  }

  func cancelPairing() {
    account.cancelPairing()
  }

  func signOut() async {
    await account.signOut()
    follow()
  }

  func refresh() async {
    guard account.phase != .signedOut else { return }
    await account.refresh()
    follow()
  }

  @discardableResult func openToday(url: URL, title: String, in space: String) -> SyncedNode {
    if showsAccount { return account.openToday(url: url, title: title, in: space) }
    let tab = PhoneTabs.Tab(id: "today:" + UUID().uuidString.lowercased(), url: url, title: title, seen: .now)
    tabs.today.insert(tab, at: 0)
    save()
    return node(tab, .today)
  }

  func updateToday(_ id: String, url: URL, title: String) {
    if showsAccount { return account.updateToday(id, url: url, title: title) }
    guard let index = tabs.today.firstIndex(where: { $0.id == id }) else { return }
    var tab = tabs.today[index]
    tab.title = title.isEmpty && url == tab.url ? tab.title : title
    tab.url = url
    guard tab != tabs.today[index] else { return }
    tabs.today[index] = tab
    save()
  }

  func sawToday(_ id: String) {
    if showsAccount { return account.sawToday(id) }
    let now = Date.now
    guard let index = tabs.today.firstIndex(where: { $0.id == id }), now.timeIntervalSince(tabs.today[index].seen ?? .distantPast) >= 3600
    else { return }
    tabs.today[index].seen = now
    save()
  }

  func closeToday(_ id: String) {
    if showsAccount { return account.closeToday(id) }
    guard tabs.today.contains(where: { $0.id == id }) else { return }
    tabs.today.removeAll { $0.id == id }
    save()
  }

  @discardableResult func pin(today id: String) -> SyncedNode? {
    if showsAccount { return account.pin(today: id) }
    guard let index = tabs.today.firstIndex(where: { $0.id == id }) else { return nil }
    var tab = tabs.today.remove(at: index)
    tab.id = String(id.dropFirst("today:".count))
    tab.seen = nil
    tabs.pinned.append(tab)
    save()
    return node(tab, .pin)
  }

  @discardableResult func unpin(_ id: String) -> SyncedNode? {
    if showsAccount { return account.unpin(id) }
    guard let index = tabs.pinned.firstIndex(where: { $0.id == id }) else { return nil }
    var tab = tabs.pinned.remove(at: index)
    tab.id = "today:" + id
    tab.seen = .now
    tabs.today.insert(tab, at: 0)
    save()
    return node(tab, .today)
  }

  @discardableResult func move(_ id: String, to space: String) -> SyncedNode? {
    showsAccount ? account.move(id, to: space) : nil
  }

  func rename(_ id: String, to name: String) {
    if showsAccount { account.rename(id, to: name) }
  }

  private func node(_ tab: PhoneTabs.Tab, _ kind: SyncedNode.Kind) -> SyncedNode {
    SyncedNode(id: tab.id, kind: kind, space: Self.space.id, url: tab.url, title: tab.title, seen: tab.seen)
  }

  private func save() {
    try? JSONEncoder().encode(tabs).write(to: file, options: .atomic)
  }

  private func watch() {
    withObservationTracking {
      _ = account.phase
      _ = account.spaces.isEmpty
    } onChange: { [weak self] in
      Task { @MainActor in
        self?.follow()
        self?.watch()
      }
    }
  }

  private func follow() {
    let ready = account.phase == .ready && (showsAccount || !account.spaces.isEmpty)
    if ready { join() }
    guard ready != showsAccount else { return tell() }
    showsAccount = ready
    if ready {
      let moved = moves
      moves = [:]
      joined?(moved)
    }
  }

  private func tell() {
    guard !moves.isEmpty, let joined else { return }
    let moved = moves
    moves = [:]
    joined(moved)
  }

  private func join() {
    guard !tabs.isEmpty, let space = account.spaces.first?.id else { return }
    for tab in tabs.today.reversed() {
      moves[tab.id] = account.openToday(url: tab.url, title: tab.title, in: space).id
      tabs.today.removeAll { $0.id == tab.id }
      save()
    }
    for tab in tabs.pinned {
      if let pin = allPinned(in: space).first(where: { $0.kind == .pin && Self.same($0.url, tab.url) }) {
        moves[tab.id] = pin.id
      } else {
        let today = account.openToday(url: tab.url, title: tab.title, in: space)
        moves[tab.id] = account.pin(today: today.id)?.id ?? today.id
      }
      tabs.pinned.removeAll { $0.id == tab.id }
      save()
    }
  }

  private func allPinned(in space: String, folder: String? = nil) -> [SyncedNode] {
    account.pinned(in: space, folder: folder).flatMap { $0.kind == .folder ? allPinned(in: space, folder: $0.id) : [$0] }
  }

  nonisolated static func same(_ one: URL?, _ other: URL?) -> Bool {
    func written(_ url: URL?) -> String? {
      guard let url, var parts = URLComponents(url: url, resolvingAgainstBaseURL: true) else { return url?.absoluteString }
      if parts.path.isEmpty { parts.path = "/" }
      return parts.string
    }
    return written(one) == written(other)
  }
}

extension PhoneAccount: PasswordSource {
  var passwords: (any IloPasswords)? { showsAccount ? account as? any IloPasswords : nil }
}
