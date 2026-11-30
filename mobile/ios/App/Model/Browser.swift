import IloSync
import Observation
import PassKit
import UIKit
import WebKit

struct Prompt: Identifiable {
  enum Kind {
    case leave(URL)
    case download(name: String)
    case says(String)
    case asks(String)
    case wants(String)
    case notice(String)
    case unopened(Handed, name: String)
    case resend
  }

  var atFoot: Bool {
    if case .resend = kind { true } else { false }
  }

  let id = UUID()
  let kind: Kind
  let host: String
  fileprivate let answer: (Bool) -> Void
}

final class Places {
  var frames: [String: CGRect] = [:]
  var bar = CGRect.zero
}

struct Zoom: Equatable {
  var rect: CGRect
  var ontoCard: Bool
}

struct PrivateTab: Identifiable {
  let tab: WebTab
  var space: String

  var id: String { tab.id }
}

@Observable
final class Browser {
  enum Sheet: Equatable {
    case actions, settings, signIn
    case history
    case downloads
    case archive
    case more
    case folder(String)
  }

  let account: any IloAccount
  let settings: Settings
  let cache: TabCache
  let favicons: Favicons
  @ObservationIgnored let history: History?
  let downloads: Downloads
  let archive: Archive?
  @ObservationIgnored let places = Places()

  var space: String? {
    didSet { settings.space = space }
  }
  private(set) var shown: String?
  private(set) var pageOpen = false
  private(set) var zoom = Zoom(rect: .zero, ontoCard: false)
  private(set) var last: String?
  private(set) var cover: UIImage?
  private(set) var slide = 0
  private(set) var peek: WebTab?
  private(set) var privateTabs: [PrivateTab] = []
  @ObservationIgnored private var privateCopies: [String: [URL]] = [:]
  var openFolders: Set<String> = []
  var sheet: Sheet?
  var searchingPage = false
  private(set) var prompt: Prompt?
  var looking: URL?
  var passes: [PKPass] = []
  var adding: Invite?
  private(set) var printing: WebTab?
  var copying: URL?
  var typed = ""
  var shared: URL? {
    didSet { if shared != oldValue { downloads.discard(oldValue) } }
  }
  var wantsKeyboard: Bool

  @ObservationIgnored private var tabs: [String: WebTab] = [:]
  @ObservationIgnored private var live = LiveTabs(limit: 4)
  @ObservationIgnored private var resumed = false
  @ObservationIgnored private var sending = UIBackgroundTaskIdentifier.invalid

  init(
    account: any IloAccount, settings: Settings, cache: TabCache, favicons: Favicons, downloads: Downloads, history: History? = nil,
    archive: Archive? = nil
  ) {
    self.account = account
    self.archive = archive
    self.settings = settings
    self.cache = cache
    self.favicons = favicons
    self.history = history
    self.downloads = downloads
    space = settings.space
    wantsKeyboard = settings.keyboardOnLaunch
    (account as? PhoneAccount)?.joined = { [weak self] in self?.joined($0) }
    watch()
  }

  var currentSpace: SyncedSpace? {
    account.spaces.first { $0.id == space } ?? account.spaces.first
  }

  var page: WebTab? {
    shown.flatMap { tabs[$0] }
  }

  var folderOpen: String? {
    if case .folder(let id) = sheet { id } else { nil }
  }

  func resume() {
    guard !resumed, account.phase == .ready else { return }
    resumed = true
    if let id = settings.pageToResume(), let node = account.node(id) {
      open(node)
      pageOpen = shown != nil
      wantsKeyboard = false
    }
  }

  func open(_ node: SyncedNode) {
    guard node.kind != .folder, let url = node.url else { return }
    let tab = tabs[node.id] ?? make(node, at: url, entered: false)
    if node.kind == .today {
      if settings.awayTabs.contains(node.id) {
        settings.awayTabs.remove(node.id)
        archive?.back(node.id)
      }
      account.sawToday(node.id)
    }
    space = node.space
    show(tab, from: places.frames[node.id].map { Zoom(rect: $0, ontoCard: node.kind == .today) })
  }

  func openNew(_ url: URL, title: String = "", typed: Bool = false) {
    guard let space = currentSpace else { return }
    let node = account.openToday(url: url, title: title, in: space.id)
    show(make(node, at: url, entered: true, typed: typed), from: nil)
  }

  func openBehind(_ url: URL, from tab: WebTab? = nil) {
    guard let space = currentSpace else { return }
    if let tab, tab.isPrivate {
      makePrivate(in: space.id, from: tab).load(url)
    } else {
      account.openToday(url: url, title: "", in: space.id)
    }
  }

  func search(_ text: String, from tab: WebTab) {
    guard tab === page || tab === peek else { return }
    slide = 0
    openNew(settings.searchEngine.search(text), from: tab)
  }

  private func openNew(_ url: URL, from tab: WebTab) {
    guard tab.isPrivate else { return openNew(url) }
    guard let space = currentSpace else { return }
    let new = makePrivate(in: space.id, from: tab)
    new.load(url, entered: true)
    show(new, from: nil)
  }

  func openPrivate() {
    guard let space = currentSpace else { return }
    slide = 0
    show(makePrivate(in: space.id), from: nil)
    searchingPage = true
  }

  func openPrivateBehind(_ url: URL) {
    guard let space = currentSpace else { return }
    makePrivate(in: space.id).load(url)
  }

  func open(_ tab: WebTab) {
    guard let held = privateTabs.first(where: { $0.tab === tab }) else { return }
    space = held.space
    show(tab, from: places.frames[tab.id].map { Zoom(rect: $0, ontoCard: false) })
  }

  var showsPrivate: Bool {
    if pageOpen, let page { return page.isPrivate }
    return currentSpace.map { !privateTabs(in: $0.id).isEmpty } ?? false
  }

  func privateTabs(in space: String) -> [WebTab] {
    privateTabs.filter { $0.space == space }.map(\.tab)
  }

  @discardableResult
  private func makePrivate(in space: String, from parent: WebTab? = nil, window: WKWebViewConfiguration? = nil) -> WebTab {
    let tab = WebTab(
      id: "private:\(UUID().uuidString)", role: .private, browser: self, window: window, opener: window == nil ? nil : parent, from: parent)
    tabs[tab.id] = tab
    privateTabs.append(PrivateTab(tab: tab, space: space))
    return tab
  }

  private func closePrivate(_ id: String) {
    guard let index = privateTabs.firstIndex(where: { $0.id == id }) else { return }
    let tab = privateTabs.remove(at: index).tab
    for copy in privateCopies.removeValue(forKey: id) ?? [] { downloads.discard(copy) }
    let store = tab.webView.configuration.websiteDataStore
    guard !privateTabs.contains(where: { $0.tab.webView.configuration.websiteDataStore === store }) else { return }
    Task { await store.removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: .distantPast) }
  }

  private func rehomePrivate() {
    guard let here = currentSpace?.id else { return }
    for index in privateTabs.indices where !account.spaces.contains(where: { $0.id == privateTabs[index].space }) {
      privateTabs[index].space = here
    }
  }

  func go(_ destination: Destination) {
    let typed = if case .page = destination { true } else { false }
    if searchingPage, let page {
      searchingPage = false
      page.load(destination.url, entered: true, typed: typed)
    } else {
      openNew(destination.url, typed: typed)
    }
  }

  func opened() {
    pageOpen = true
  }

  static let historyMatches = 3

  func tab(at url: URL) -> SyncedNode? {
    guard let space = currentSpace else { return nil }
    return (today(in: space.id) + account.allPinned(in: space.id)).first { $0.kind != .folder && $0.url == url }
  }

  func tabs(matching query: String) -> [SyncedNode] {
    guard let space = currentSpace else { return [] }
    return Matches.rank(query, in: today(in: space.id) + account.allPinned(in: space.id))
  }

  func pages(matching query: String) async -> [Visit] {
    guard let history, let space = currentSpace, !query.trimmingCharacters(in: .whitespaces).isEmpty else { return [] }
    let open = Set((today(in: space.id) + account.allPinned(in: space.id)).compactMap(\.url))
    let found = (try? await history.store.search(query, limit: Self.historyMatches + open.count)) ?? []
    return Array(found.filter { !open.contains($0.url) }.prefix(Self.historyMatches))
  }

  private func waiting(at url: URL) -> SyncedNode? {
    let away = settings.awayTabs
    guard !away.isEmpty, let space = currentSpace else { return nil }
    return account.today(in: space.id).first { away.contains($0.id) && $0.url == url }
  }

  func revisit(_ visit: Visit) {
    slide = 0
    if let open = tab(at: visit.url) ?? waiting(at: visit.url) {
      self.open(open)
    } else if searchingPage, let page {
      searchingPage = false
      page.load(visit.url, entered: true)
    } else {
      openNew(visit.url, title: visit.title)
    }
  }

  func leave() {
    guard let page else { return }
    page.settle(finished: true)
    takePicture(of: page)
    seenUntilNow(page)
    cover = nil
    sheet = nil
    searchingPage = false
    peek = nil
    aim()
    pageOpen = false
  }

  func aim() {
    guard let page else { return }
    zoom = places.frames[page.id].map { Zoom(rect: $0, ontoCard: page.role == .today) } ?? Zoom(rect: places.bar, ontoCard: false)
  }

  func left(_ id: String) {
    if !pageOpen, shown == id { shown = nil }
  }

  func step(_ offset: Int) -> Bool {
    guard let shown, let space = currentSpace else { return false }
    if page?.isPrivate == true {
      let beside = privateTabs(in: space.id)
      guard let index = beside.firstIndex(where: { $0.id == shown }), beside.indices.contains(index + offset) else { return false }
      slide = offset
      open(beside[index + offset])
      return true
    }
    let today = self.today(in: space.id)
    guard let index = today.firstIndex(where: { $0.id == shown }), today.indices.contains(index + offset) else { return false }
    slide = offset
    open(today[index + offset])
    return true
  }

  func close(_ id: String, byUser: Bool = true) {
    let node = byUser ? archivable(id) : nil
    guard !forget(id) else { return }
    account.closeToday(id)
    guard account.node(id) == nil else { return }
    if settings.awayTabs.contains(id) { settings.awayTabs.remove(id) }
    if let node { archive?.keep(node) }
  }

  @discardableResult private func forget(_ id: String) -> Bool {
    if shown == id {
      shown = nil
      pageOpen = false
    }
    if last == id { last = nil }
    let wasPrivate = tabs[id]?.isPrivate == true
    tabs[id] = nil
    places.frames[id] = nil
    if wasPrivate {
      closePrivate(id)
      return true
    }
    live.remove(id)
    cache.forget(id)
    return false
  }

  private func archivable(_ id: String) -> SyncedNode? {
    guard let node = account.node(id), node.kind == .today, Archive.keeps(node.url) else { return nil }
    return node
  }

  func today(in space: String) -> [SyncedNode] {
    let away = settings.awayTabs
    let today = account.today(in: space)
    return away.isEmpty ? today : today.filter { !away.contains($0.id) }
  }

  func archiveUnseen(now: Date = .now) async {
    guard let archive, listsEveryTab else { return }
    guard account.problem == nil else { return }
    await archive.loaded()
    var due: [SyncedNode] = []
    var closed = 0
    if let after = settings.archiveAfter.interval {
      let unseen = account.spaces.flatMap { account.today(in: $0.id) }.filter { node in
        guard let seen = node.seen else { return false }
        return now.timeIntervalSince(seen) >= after
      }
      for id in unseen.map(\.id) where id != shown {
        if let tab = tabs[id], await tab.isPlaying() {
          account.sawToday(id)
          continue
        }
        guard id != shown, let node = archivable(id) else { continue }
        guard account.isOnlyHere(id) else {
          due.append(node)
          continue
        }
        account.closeToday(id)
        guard account.node(id) == nil else { continue }
        forget(id)
        if archive.keep(node, at: now) { closed += 1 }
      }
    }
    let left = archive.follow(due, closed: { self.closed($0) }, at: now)
    for id in left {
      live.remove(id)
      unload(id)
      places.frames[id] = nil
      if last == id { last = nil }
    }
    let away = Set(due.map(\.id))
    if away != settings.awayTabs { settings.awayTabs = away }
    archive.prune(now: now)
    settings.archivedUnseen(closed + left.count)
  }

  private func closed(_ tab: ArchivedTab) -> Bool {
    guard (account as? PhoneAccount)?.showsAccount ?? true, let id = tab.node, account.node(id) == nil else { return false }
    return pin(of: tab) == nil
  }

  private func pin(of tab: ArchivedTab) -> SyncedNode? {
    account.allPinned(in: tab.space).first { $0.kind == .pin && $0.url == tab.url }
  }

  private func followArchive(now: Date = .now) {
    guard let archive, listsEveryTab else { return }
    let gone = archive.tabs.filter { tab in tab.node.map { account.node($0)?.kind != .today } ?? false }
    guard !gone.isEmpty else { return }
    archive.left(gone, closed: closed, at: now)
    let away = settings.awayTabs.subtracting(gone.compactMap(\.node))
    if away != settings.awayTabs { settings.awayTabs = away }
  }

  func restore(_ tab: ArchivedTab) {
    guard let archive else { return }
    if let id = tab.node {
      if let node = account.node(id), node.kind == .today {
        guard archive.take(tab) else { return }
        slide = 0
        return open(node)
      }
      if settings.awayTabs.contains(id) { settings.awayTabs.remove(id) }
      if let pin = pin(of: tab) {
        guard archive.take(tab) else { return }
        slide = 0
        return open(pin)
      }
    }
    guard let space = account.spaces.first(where: { $0.id == tab.space }) ?? currentSpace, archive.take(tab) else { return }
    let node = account.openToday(url: tab.url, title: tab.title, in: space.id)
    slide = 0
    self.space = space.id
    show(make(node, at: tab.url, entered: false), from: nil)
  }

  func discard(_ tab: ArchivedTab) {
    if let id = tab.node {
      close(id)
    } else {
      archive?.forget(tab)
    }
  }

  private func seenUntilNow(_ tab: WebTab) {
    if tab.role == .today { account.sawToday(tab.id) }
  }

  private var listsEveryTab: Bool {
    (account as? PhoneAccount)?.listsEveryTab ?? (account.phase == .ready)
  }

  func togglePin() {
    guard let page else { return }
    let old = page.id
    switch page.role {
    case .today:
      guard let node = account.pin(today: old) else { return }
      rename(page, to: node.id)
      page.role = .pinned(home: node.url ?? page.url ?? URL(string: "about:blank")!)
    case .pinned:
      guard let node = account.unpin(old) else { return }
      rename(page, to: node.id)
      page.role = .today
    case .peek, .private:
      break
    }
  }

  func spacesToMove(_ id: String) -> [SyncedSpace] {
    guard let node = account.node(id), node.kind != .folder else { return [] }
    return account.spaces.filter { $0.id != node.space }
  }

  func move(_ id: String, to space: String) {
    guard let node = account.move(id, to: space) else { return }
    if node.id != id {
      if let tab = tabs[id] {
        rename(tab, to: node.id)
      } else {
        cache.rename(id, to: node.id)
      }
      settings.movedTile(id, to: node.id)
    }
    if pageOpen, shown == node.id { self.space = node.space }
  }

  private func joined(_ moves: [String: String]) {
    for (old, new) in moves {
      if let tab = tabs[old] {
        rename(tab, to: new)
      } else {
        cache.rename(old, to: new)
      }
    }
    if !account.spaces.contains(where: { $0.id == space }) { space = account.spaces.first?.id }
    rehomePrivate()
  }

  private func rename(_ tab: WebTab, to id: String) {
    let old = tab.id
    guard old != id else { return }
    tabs[old] = nil
    tabs[id] = tab
    tab.id = id
    live.rename(old, to: id)
    cache.rename(old, to: id)
    places.frames[old] = nil
    if shown == old { shown = id }
    if last == old { last = id }
  }

  private func make(_ node: SyncedNode, at url: URL, entered: Bool, typed: Bool = false) -> WebTab {
    let tab = WebTab(id: node.id, role: node.kind == .pin ? .pinned(home: url) : .today, browser: self)
    tabs[node.id] = tab
    Task {
      tab.bringBack(await cache.typed(of: node.id))
      if let saved = await cache.saved(of: node.id), saved.url == url {
        tab.restore(saved.state, else: url)
      } else {
        tab.load(url, entered: entered, typed: typed)
      }
    }
    return tab
  }

  private func show(_ tab: WebTab, from zoom: Zoom?) {
    if let page, page !== tab {
      page.settle(finished: true)
      takePicture(of: page)
      seenUntilNow(page)
    }
    if !tab.isPrivate {
      let openers = Set(tabs.values.compactMap { $0.opener?.id })
      for id in live.show(tab.id, keeping: openers, holding: Set(tabs.values.filter(\.holdsText).map(\.id))) { unload(id) }
    }
    sheet = nil
    searchingPage = false
    peek = nil
    if !pageOpen {
      self.zoom = zoom ?? Zoom(rect: places.bar, ontoCard: false)
      cover = self.zoom.ontoCard ? cache.picture(of: tab.id) : nil
    }
    shown = tab.id
    last = tab.id
  }

  private func unload(_ id: String) {
    guard let tab = tabs.removeValue(forKey: id) else { return }
    save(tab)
  }

  private func save(_ tab: WebTab) {
    guard !tab.isPrivate else { return }
    tab.settle(finished: true)
    if let state = tab.state, !tab.loginState.filled, !tab.stateHoldsPost {
      cache.keep(TabCache.Saved(url: account.node(tab.id)?.url, state: state), of: tab.id)
    }
  }

  private func takePicture(of tab: WebTab) {
    guard tab.role == .today, !tab.loginState.filled else { return }
    Task {
      if let picture = await tab.picture(), tab.role == .today, !tab.loginState.filled { cache.keep(picture, of: tab.id) }
    }
  }

  func peeks(_ url: URL, from tab: WebTab) -> Bool {
    guard case .pinned(let home) = tab.role, !Site.same(home, url) else { return false }
    let peek = WebTab(id: "peek", role: .peek, browser: self)
    peek.load(url)
    self.peek = peek
    return true
  }

  func closePeek() {
    peek = nil
  }

  func keepPeek() {
    guard let peek, let url = peek.url, let space = currentSpace else { return }
    let node = account.openToday(url: url, title: peek.title, in: space.id)
    peek.id = node.id
    peek.role = .today
    tabs[node.id] = peek
    show(peek, from: nil)
  }

  let exceptions = CertificateExceptions()

  func stateBegan(in tab: WebTab) {
    if tab.role == .today { cache.forgetPicture(of: tab.id) }
  }

  func state(of id: String) -> PageState? {
    tabs[id]?.pageState
  }

  var signingIn: WebTab? {
    guard pageOpen, sheet == nil, !searchingPage, prompt == nil, let tab = peek ?? page, tab.signIn != nil else { return nil }
    return tab
  }

  func navigated(_ tab: WebTab, to write: NavigationWrites.Write) {
    guard tab.role == .today, ["http", "https"].contains(write.url.scheme) else { return }
    let node = account.node(tab.id)
    if node?.url != write.url || node?.title != write.title {
      account.updateToday(tab.id, url: write.url, title: write.title)
    }
  }

  func finished(_ tab: WebTab) {
    guard let page = tab.url else { return }
    Task {
      let icon = await tab.iconLink()
      if tab.isPrivate {
        let address = icon ?? URL(string: "/favicon.ico", relativeTo: page)?.absoluteURL
        if let address, let image = await favicons.passing(address), tab.url?.host() == page.host() { tab.icon = image }
      } else if let icon {
        await favicons.learn(icon, for: page)
      }
    }
  }

  func opensWindow(_ url: URL, from tab: WebTab) {
    if tab.role == .peek {
      tab.load(url)
    } else if !peeks(url, from: tab) {
      slide = 0
      openNew(url, from: tab)
    }
  }

  func opensWindow(at url: URL?, from tab: WebTab, with configuration: WKWebViewConfiguration) -> WebTab? {
    guard tab === page || tab === peek, let space = currentSpace else { return nil }
    let blank = url.map { $0.absoluteString.isEmpty || $0.scheme?.lowercased() == "about" } ?? true
    let address = blank ? URL(string: "about:blank")! : url!
    guard blank || ["http", "https"].contains(address.scheme?.lowercased()) else { return nil }
    if tab.role == .peek {
      if !blank { tab.load(address) }
      return nil
    }
    if case .pinned(let home) = tab.role, !blank, !Site.same(home, address) {
      let peek = WebTab(id: "peek", role: .peek, browser: self, window: configuration, opener: tab)
      self.peek = peek
      return peek
    }
    if tab.isPrivate {
      let window = makePrivate(in: space.id, from: tab, window: configuration)
      slide = 0
      show(window, from: nil)
      return window
    }
    let node = account.openToday(url: address, title: "", in: space.id)
    let window = WebTab(id: node.id, role: .today, browser: self, window: configuration, opener: tab)
    tabs[node.id] = window
    slide = 0
    show(window, from: nil)
    return window
  }

  func closedItself(_ tab: WebTab) {
    if tab === peek { return closePeek() }
    guard tab.role == .today || tab.isPrivate, tabs[tab.id] === tab else { return }
    let open = pageOpen
    let back = shown == tab.id ? tab.opener : nil
    close(tab.id, byUser: false)
    if let back, tabs[back.id] === back {
      slide = -1
      show(back, from: nil)
      pageOpen = open
    }
  }

  func ask(_ kind: Prompt.Kind, from tab: WebTab) async -> Bool {
    guard prompt == nil, isUp(tab) else { return false }
    return await withCheckedContinuation { continuation in
      prompt = Prompt(kind: kind, host: Site.name(of: tab.url)) { continuation.resume(returning: $0) }
    }
  }

  func isUp(_ tab: WebTab) -> Bool {
    tab === page || tab === peek
  }

  func ask(_ question: String, suggesting answer: String, from tab: WebTab) async -> String? {
    guard prompt == nil else { return nil }
    typed = answer
    guard await ask(.wants(question), from: tab) else { return nil }
    return typed
  }

  func answer(_ yes: Bool) {
    let asked = prompt
    prompt = nil
    asked?.answer(yes)
  }

  func tell(_ text: String) {
    guard prompt == nil else { return }
    prompt = Prompt(kind: .notice(text), host: "") { _ in }
  }

  func link(_ url: URL, from tab: WebTab? = nil) -> URL {
    Blocker.shared.handedOn(url, in: tab?.webView)
  }

  func copyLink(_ url: URL, from tab: WebTab? = nil) {
    UIPasteboard.general.url = link(url, from: tab)
  }

  func open(_ file: URL) {
    switch FileKind.of(file) {
    case .passes(let found): passes = found
    case .invite(let invite): adding = invite
    case .looked: looking = file
    case .other: shared = file
    }
  }

  func hand(_ file: URL?, from tab: WebTab) {
    guard let file else { return tell("The file didn't download.") }
    guard isUp(tab), prompt == nil, !systemSheetUp else { return downloads.discard(file) }
    switch FileKind.of(file) {
    case .passes(let found):
      passes = found
      downloads.discard(file)
    case .invite(let invite):
      adding = invite
      downloads.discard(file)
    case .looked, .other:
      let name = file.lastPathComponent
      Task {
        if await ask(.unopened(Handed(type: nil, name: name) ?? .invite, name: name), from: tab) {
          downloads.keep(file, listed: !tab.isPrivate)
        } else {
          downloads.discard(file)
        }
      }
    }
  }

  private var systemSheetUp: Bool {
    !passes.isEmpty || adding != nil || looking != nil || shared != nil || copying != nil || printing != nil
  }

  func print(_ tab: WebTab) {
    guard isUp(tab), tab.canPrint, prompt == nil, !systemSheetUp else { return }
    printing = tab
  }

  func printed() {
    let tab = printing
    printing = nil
    tab?.printed()
  }

  func copy(of tab: WebTab) async -> URL? {
    guard let url = tab.url else { return nil }
    let copy = await downloads.copy(of: url, from: tab.webView)
    guard let copy, tab.isPrivate else { return copy }
    guard tabs[tab.id] === tab else {
      downloads.discard(copy)
      return nil
    }
    privateCopies[tab.id, default: []].append(copy)
    return copy
  }

  func background() {
    if let page, pageOpen {
      takePicture(of: page)
      seenUntilNow(page)
    }
    for tab in tabs.values { save(tab) }
    settings.leftPage(pageOpen && page?.isPrivate != true ? shown : nil)
    downloads.leftScreen()
    send()
  }

  private func send() {
    guard account.phase == .ready, sending == .invalid else { return }
    sending = UIApplication.shared.beginBackgroundTask(withName: "sync") { [weak self] in self?.sent() }
    Task {
      await account.refresh()
      sent()
    }
  }

  private func sent() {
    guard sending != .invalid else { return }
    UIApplication.shared.endBackgroundTask(sending)
    sending = .invalid
  }

  func foreground() {
    downloads.cameBack()
    Task {
      await account.refresh()
      prune()
      await archiveUnseen()
    }
  }

  private func prune() {
    guard listsEveryTab else { return }
    var ids: Set<String> = []
    func collect(_ space: String, _ folder: String?) {
      for node in account.pinned(in: space, folder: folder) {
        ids.insert(node.id)
        if node.kind == .folder { collect(space, node.id) }
      }
    }
    for space in account.spaces {
      ids.formUnion(account.today(in: space.id).map(\.id))
      collect(space.id, nil)
    }
    lookAtTiles(forgetting: true)
    for (id, tab) in tabs where !ids.contains(id) && !tab.isPrivate {
      tabs[id] = nil
      live.remove(id)
      if shown == id {
        shown = nil
        pageOpen = false
      }
    }
    cache.prune(keeping: ids)
    rehomePrivate()
  }

  private func lookAtTiles(forgetting: Bool) {
    guard listsEveryTab else { return }
    var tiles = Dictionary(settings.favourites.map { (DockSlot.id(of: $0.url), DockSlot.id(of: $0.url)) }, uniquingKeysWith: { first, _ in first })
    func collect(_ space: String, _ folder: String?) {
      for node in account.pinned(in: space, folder: folder) {
        tiles[node.id] = DockTiles.mark(of: node)
        if node.kind == .folder { collect(space, node.id) }
      }
    }
    for space in account.spaces { collect(space.id, nil) }
    settings.keepHidden(among: tiles, forgetting: forgetting)
  }

  private func watch() {
    withObservationTracking {
      for space in account.spaces {
        _ = account.today(in: space.id)
        _ = account.allPinned(in: space.id)
      }
    } onChange: { [weak self] in
      Task { @MainActor in
        guard let self else { return }
        self.lookAtTiles(forgetting: false)
        self.followArchive()
        self.watch()
      }
    }
  }

  func signOut() async {
    if let phone = account as? PhoneAccount, !phone.showsAccount {
      await phone.signOut()
      return prune()
    }
    shown = nil
    pageOpen = false
    peek = nil
    sheet = nil
    last = nil
    openFolders = []
    for held in privateTabs { closePrivate(held.id) }
    tabs = [:]
    live = LiveTabs(limit: live.limit)
    cache.prune(keeping: [])
    await account.signOut()
    space = account.spaces.first?.id
    await archiveUnseen()
  }
}
