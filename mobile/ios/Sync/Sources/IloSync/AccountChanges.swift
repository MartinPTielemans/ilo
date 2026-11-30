import Foundation

extension Account {
  func effective(_ tag: String) -> SpaceEntity? {
    let change = state.changes[tag]
    if change?.deleted == true { return nil }
    guard var entity = change?.created ?? state.records[tag]?.entity ?? state.local?[tag] else {
      return nil
    }
    if let change {
      if let name = change.name { entity.name = name }
      if let url = change.url { entity.url = url }
      if let title = change.title { entity.title = title }
      if let seen = change.seen, Self.isLater(seen, than: entity.seen) { entity.seen = seen }
      if let space = change.space { entity.space = space }
      if let position = change.position { entity.position = position }
    }
    return entity
  }

  private static func isLater(_ seen: Int64, than known: Int64?) -> Bool {
    seen >= (known ?? 0) + 3600
  }

  func changed() {
    rebuild()
    persist()
  }

  func persist() {
    guard session != nil else { return }
    do {
      try store.save(JSONEncoder().encode(state))
    } catch {
      problem = Said.notKept
    }
  }

  func rebuild() {
    var entities: [SpaceEntity] = []
    for tag in Set(state.records.keys).union(state.changes.keys).union((state.local ?? [:]).keys) {
      guard let entity = effective(tag) else { continue }
      if entity.kind == nil, state.records[tag]?.readOnly == true { continue }
      entities.append(entity)
    }
    let ordered = Self.ordered(entities)
    let spaces = ordered.filter { ($0.kind ?? .space) == .space }.map {
      SyncedSpace(
        id: $0.id ?? "", name: $0.name ?? "", color: $0.color, icon: $0.icon ?? "",
        theme: $0.theme ?? "")
    }
    let known = Set(spaces.map(\.id))
    let folders = Set(ordered.filter { $0.kind == .folder }.compactMap(\.id))
    var nodes: [String: SyncedNode] = [:]
    var pinned: [ListKey: [SyncedNode]] = [:]
    var today: [String: [SyncedNode]] = [:]
    for entity in ordered {
      guard let id = entity.id, let kind = entity.kind, kind != .space,
        let space = entity.space, known.contains(space)
      else { continue }
      var node = SyncedNode(
        id: id, kind: kind == .today ? .today : kind == .folder ? .folder : .pin, space: space,
        name: entity.name ?? "", url: kind == .folder ? nil : entity.url.flatMap { URL(string: $0) },
        title: entity.title ?? "", icon: entity.icon ?? "")
      if kind == .today {
        node.seen = entity.seen.map { Date(timeIntervalSince1970: Double($0)) }
        today[space, default: []].append(node)
      } else {
        node.parent = entity.parent.flatMap { folders.contains($0) && $0 != id ? $0 : nil }
        pinned[ListKey(space: space, folder: node.parent), default: []].append(node)
      }
      nodes[id] = node
    }
    if self.spaces != spaces { self.spaces = spaces }
    if self.nodes != nodes { self.nodes = nodes }
    if pinnedLists != pinned { pinnedLists = pinned }
    if todayLists != today { todayLists = today }
  }

  private static func ordered(_ entities: [SpaceEntity]) -> [SpaceEntity] {
    entities.map { ($0, position(of: $0)) }.sorted { a, b in
      if a.1.isValid != b.1.isValid { return a.1.isValid }
      if a.1 != b.1 { return a.1.lessThan(b.1) }
      return (a.0.id ?? "") < (b.0.id ?? "")
    }.map(\.0)
  }

  private static func position(of entity: SpaceEntity) -> UniquePosition {
    UniquePosition(proto: entity.position ?? [])
  }

  private func change(_ tag: String, _ body: (inout Change) -> Void) {
    var change = state.changes[tag] ?? Change()
    body(&change)
    revision += 1
    change.revision = revision
    state.changes[tag] = change
  }

  private func edit(_ tag: String, _ body: (inout SpaceEntity) -> Void) {
    guard let before = effective(tag) else { return }
    var wanted = before
    body(&wanted)
    guard wanted != before else { return }
    change(tag) { change in
      if change.created != nil, change.sent != true {
        change.created = wanted
        return
      }
      if wanted.name != before.name { change.name = wanted.name }
      if wanted.url != before.url { change.url = wanted.url }
      if wanted.title != before.title || wanted.url != before.url {
        change.title = wanted.title
        change.page = wanted.url
      }
      if wanted.seen != before.seen { change.seen = wanted.seen }
      if wanted.space != before.space {
        change.space = wanted.space
        change.position = wanted.position
      }
    }
    if !sending.contains(tag) { rebase(tag) }
  }

  func rebase(_ tag: String) {
    guard var change = state.changes[tag], !change.deleted else { return }
    if change.created != nil, change.sent != true { return }
    guard let known = change.created ?? state.records[tag]?.entity else {
      state.changes[tag] = nil
      return
    }
    if change.name == known.name { change.name = nil }
    if change.url == known.url { change.url = nil }
    if change.title != nil, change.page != (change.url ?? known.url) || change.title == known.title {
      change.title = nil
    }
    if change.title == nil { change.page = nil }
    if let seen = change.seen, !Self.isLater(seen, than: known.seen) { change.seen = nil }
    if change.space == known.space {
      change.space = nil
      change.position = nil
    }
    if change.created == nil, change.name == nil, change.url == nil, change.title == nil, change.seen == nil,
      change.space == nil
    {
      state.changes[tag] = nil
    } else {
      state.changes[tag] = change
    }
  }

  func heard(_ tag: String) {
    if state.changes[tag]?.created != nil, state.changes[tag]?.sent == true {
      state.changes[tag]?.created = nil
      state.changes[tag]?.sent = nil
    }
    rebase(tag)
  }

  private func remove(_ tag: String) {
    change(tag) { $0 = Change(deleted: true) }
  }

  private func wrote() {
    changed()
    settleTask?.cancel()
    settleTask = Task { [weak self, settle] in
      try? await Task.sleep(for: settle)
      guard !Task.isCancelled, let self else { return }
      self.settleTask = nil
      self.requestSync()
    }
  }

  private func writable(_ tag: String) -> Bool {
    guard state.records[tag]?.writable == false else { return true }
    problem = Said.newer
    return false
  }

  static func address(_ url: URL) -> String? {
    guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https",
      var parts = URLComponents(url: url, resolvingAgainstBaseURL: true)
    else { return nil }
    if parts.path.isEmpty { parts.path = "/" }
    guard let text = parts.string, text.utf8.count < 2 << 20, hasHostAndPort(text) else { return nil }
    return text
  }

  private static func hasHostAndPort(_ address: String) -> Bool {
    guard let start = address.range(of: "://")?.upperBound else { return false }
    let authority = address[start...].prefix { !"/?#\\".contains($0) }
    var host = authority.split(separator: "@", omittingEmptySubsequences: false).last ?? ""
    var port: Substring?
    if host.hasPrefix("[") {
      guard let close = host.firstIndex(of: "]") else { return false }
      let after = host[host.index(after: close)...]
      guard after.isEmpty || after.hasPrefix(":") else { return false }
      if !after.isEmpty { port = after.dropFirst() }
      host = host[...close]
    } else if let colon = host.lastIndex(of: ":") {
      port = host[host.index(after: colon)...]
      host = host[..<colon]
    }
    if let port {
      guard port.count <= 5, port.utf8.allSatisfy({ $0 >= 0x30 && $0 <= 0x39 }),
        let number = Int(port), (1...65535).contains(number)
      else { return false }
    }
    if host.hasPrefix("[") {
      var parsed = in6_addr()
      return inet_pton(AF_INET6, String(host.dropFirst().dropLast()), &parsed) == 1
    }
    let named = host.utf8.allSatisfy {
      ($0 >= 0x30 && $0 <= 0x39) || ($0 >= 0x41 && $0 <= 0x5a) || ($0 >= 0x61 && $0 <= 0x7a)
        || $0 == 0x2d || $0 == 0x2e || $0 == 0x5f
    }
    var labels = host.split(separator: ".", omittingEmptySubsequences: false)
    if labels.count > 1, labels.last == "" { labels.removeLast() }
    guard named, let last = labels.last, !labels.contains("") else { return false }
    let numeric = last.utf8.allSatisfy { $0 >= 0x30 && $0 <= 0x39 } || last.lowercased().hasPrefix("0x")
    guard numeric else { return true }
    return labels.count == 4
      && labels.allSatisfy { label in
        label.count <= 3 && (label == "0" || !label.hasPrefix("0")) && label.utf8.allSatisfy { $0 >= 0x30 && $0 <= 0x39 }
          && Int(label).map { $0 <= 255 } == true
      }
  }

  private static func now() -> Int64 {
    Int64(Date().timeIntervalSince1970)
  }

  private func firstToday(in space: String) -> UniquePosition {
    let first = todayLists[space]?.first.flatMap { effective($0.id) }.map(Self.position)
    return .before(first ?? UniquePosition(), suffix: UniquePosition.randomSuffix())
  }

  private func lastPinned(in space: String) -> UniquePosition {
    let last = (pinnedLists[ListKey(space: space, folder: nil)] ?? [])
      .compactMap { effective($0.id) }.map(Self.position).last(where: \.isValid)
    return .after(last ?? UniquePosition(), suffix: UniquePosition.randomSuffix())
  }

  @discardableResult
  public func openToday(url: URL, title: String, in space: String) -> SyncedNode {
    let id = SpaceEntity.todayPrefix + UUID().uuidString.lowercased()
    guard spaces.contains(where: { $0.id == space }) else {
      problem = Said.notAPage
      return SyncedNode(id: id, kind: .today, space: space, url: url, title: title, seen: Date())
    }
    var tab = SpaceEntity()
    tab.id = id
    tab.kind = .today
    tab.space = space
    tab.position = firstToday(in: space).proto
    tab.name = ""
    tab.title = title
    tab.icon = ""
    tab.seen = Self.now()
    if let address = Self.address(url) {
      tab.url = address
      change(id) { $0.created = tab }
      wrote()
    } else {
      tab.url = url.absoluteString
      var local = state.local ?? [:]
      local[id] = tab
      state.local = local
      changed()
    }
    return nodes[id] ?? SyncedNode(id: id, kind: .today, space: space, url: url, title: title)
  }

  public func updateToday(_ id: String, url: URL, title: String) {
    guard let tab = effective(id), tab.kind == .today else { return }
    let address = Self.address(url)
    if var local = state.local?[id] {
      local.url = address ?? url.absoluteString
      local.title = title
      guard address != nil else {
        state.local?[id] = local
        changed()
        return
      }
      state.local?[id] = nil
      change(id) { $0 = Change(created: local) }
      wrote()
      return
    }
    guard let address else { return }
    let title = title.isEmpty && address == tab.url ? tab.title ?? "" : title
    guard tab.url != address || (tab.title ?? "") != title, writable(id) else { return }
    edit(id) {
      $0.url = address
      $0.title = title
    }
    wrote()
  }

  public func sawToday(_ id: String) {
    let now = Self.now()
    guard let tab = effective(id), tab.kind == .today, Self.isLater(now, than: tab.seen) else { return }
    if state.local?[id] != nil {
      state.local?[id]?.seen = now
      changed()
      return
    }
    guard writable(id) else { return }
    edit(id) { $0.seen = now }
    wrote()
  }

  public func closeToday(_ id: String) {
    guard effective(id)?.kind == .today else { return }
    if state.local?[id] != nil {
      state.local?[id] = nil
      changed()
      return
    }
    guard writable(id) else { return }
    remove(id)
    wrote()
  }

  @discardableResult
  public func pin(today id: String) -> SyncedNode? {
    let key = SpaceEntity.key(id)
    guard let tab = effective(id), tab.kind == .today, let space = tab.space, writable(id),
      writable(key)
    else { return nil }
    guard state.local?[id] == nil else {
      problem = Said.notAPage
      return nil
    }
    var pin = SpaceEntity()
    pin.id = key
    pin.kind = .pin
    pin.space = space
    pin.position = lastPinned(in: space).proto
    pin.url = tab.url
    pin.name = tab.name ?? ""
    pin.title = tab.title ?? ""
    pin.icon = tab.icon ?? ""
    remove(id)
    change(key) { $0 = Change(created: pin) }
    wrote()
    return nodes[key]
  }

  @discardableResult
  public func unpin(_ id: String) -> SyncedNode? {
    let today = SpaceEntity.todayPrefix + id
    guard let pin = effective(id), pin.kind == .pin, let space = pin.space, writable(id),
      writable(today)
    else { return nil }
    guard let address = pin.url.flatMap({ URL(string: $0) }).flatMap(Self.address) else {
      problem = Said.notAPage
      return nil
    }
    var tab = SpaceEntity()
    tab.id = today
    tab.kind = .today
    tab.space = space
    tab.position = firstToday(in: space).proto
    tab.url = address
    tab.name = pin.name ?? ""
    tab.title = pin.title ?? ""
    tab.icon = pin.icon ?? ""
    tab.seen = Self.now()
    remove(id)
    change(today) { $0 = Change(created: tab) }
    wrote()
    return nodes[today]
  }

  @discardableResult
  public func move(_ id: String, to space: String) -> SyncedNode? {
    guard let tab = effective(id), tab.kind == .today || tab.kind == .pin, tab.space != space,
      spaces.contains(where: { $0.id == space })
    else { return nil }
    if tab.kind == .today {
      let position = firstToday(in: space).proto
      if state.local?[id] != nil {
        state.local?[id]?.space = space
        state.local?[id]?.position = position
        changed()
        return nodes[id]
      }
      guard writable(id) else { return nil }
      edit(id) {
        $0.space = space
        $0.position = position
      }
      wrote()
      return nodes[id]
    }
    guard writable(id) else { return nil }
    var pin = SpaceEntity()
    pin.id = UUID().uuidString.lowercased()
    pin.kind = .pin
    pin.space = space
    pin.position = lastPinned(in: space).proto
    pin.url = tab.url
    pin.name = tab.name ?? ""
    pin.title = tab.title ?? ""
    pin.icon = tab.icon ?? ""
    let key = pin.id ?? ""
    remove(id)
    change(key) { $0 = Change(created: pin) }
    wrote()
    return nodes[key]
  }

  public func rename(_ id: String, to name: String) {
    guard let entity = effective(id), (entity.kind ?? .space) == .space || entity.kind == .folder,
      (entity.name ?? "") != name, writable(id)
    else { return }
    edit(id) { $0.name = name }
    wrote()
  }
}
