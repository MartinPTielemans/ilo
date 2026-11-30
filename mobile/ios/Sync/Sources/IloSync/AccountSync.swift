import Foundation

enum SyncFailure: Error {
  case startOver
  case throttled(Int)
  case stale
  case background
}

extension Account {
  func requestSync() {
    guard session != nil else { return }
    if syncTask != nil {
      again = true
      return
    }
    syncTask = Task { [weak self] in
      while let self {
        self.again = false
        await self.cycle()
        if !self.again {
          self.syncTask = nil
          return
        }
      }
    }
  }

  public func refresh() async {
    settleTask?.cancel()
    settleTask = nil
    requestSync()
    await syncTask?.value
  }

  private func cycle() async {
    guard session != nil else { return }
    let generation = self.generation
    isSyncing = true
    defer { isSyncing = false }
    do {
      var said = false
      var later = false
      for pass in 1...3 {
        try await download(generation)
        if let meanwhile {
          self.meanwhile = nil
          await meanwhile()
        }
        if keys == nil {
          if hasSecret, state.nigori?.isSetUp == true, let secret = secrets.read("secret") {
            let opened = await takeSecret(Bytes(secret))
            guard generation == self.generation else { return }
            if !opened {
              try? secrets.write("secret", nil)
              hasSecret = false
              updatePhase()
              problem = Said.wordsChanged
              said = true
            }
          }
          break
        }
        let result = try await commit(generation, last: pass == 3)
        said = said || result.undone
        later = result.later
        if !result.conflicted { break }
      }
      retryDelay = Self.firstDelay
      if keys == nil, state.nigori?.isSetUp != true {
        problem = Said.setUpFirst
      } else if !said {
        problem = nil
      }
      if later { retryLater() }
    } catch {
      guard generation == self.generation else { return }
      switch error {
      case SyncFailure.startOver:
        state = SyncState()
        loginIndex = nil
        keys = nil
        try? secrets.write("keys", nil)
        updatePhase()
        changed()
        again = true
      case SyncFailure.throttled(let seconds):
        let wait = min(max(seconds, 5), 3600)
        heldUntil = Date(timeIntervalSinceNow: Double(wait))
        retry(after: .seconds(wait))
      case ServerFailure.unreachable:
        problem = Said.unreachable(server)
        retryLater()
      case AccountError.signedOut, SyncFailure.stale:
        break
      case SyncFailure.background:
        break
      default:
        problem = Said.unexpected
        retryLater()
      }
    }
  }

  private func retryLater() {
    guard !state.changes.isEmpty || hasPasswordWrites || phase == .starting else { return }
    retry(after: retryDelay)
    retryDelay = min(retryDelay * 2, Self.longestDelay)
  }

  private func retry(after delay: Duration) {
    let delay = max(delay, .seconds(heldUntil.timeIntervalSinceNow))
    retryTask?.cancel()
    retryTask = Task { [weak self] in
      try? await Task.sleep(for: delay)
      guard !Task.isCancelled, let self else { return }
      self.retryTask = nil
      self.requestSync()
    }
  }

  func send(_ message: Bytes, _ generation: Int) async throws -> SyncResponse {
    guard let api, let cacheGUID = session?.cacheGUID else { throw SyncFailure.stale }
    let access = try await accessToken()
    var response: SyncResponse
    do {
      response = try await api.command(message, access: access, cacheGUID: cacheGUID)
    } catch ServerFailure.unauthorized {
      let fresh = try await accessToken(refused: access)
      response = try await api.command(message, access: fresh, cacheGUID: cacheGUID)
    }
    guard generation == self.generation else { throw SyncFailure.stale }
    switch response.error {
    case .success: break
    case .notMyBirthday, .obsolete: throw SyncFailure.startOver
    case .throttled: throw SyncFailure.throttled(response.throttle ?? 60)
    default: throw ServerFailure.unexpected
    }
    if state.birthday.isEmpty {
      state.birthday = response.birthday
    } else if !response.birthday.isEmpty, response.birthday != state.birthday {
      throw SyncFailure.startOver
    }
    return response
  }

  private func download(_ generation: Int) async throws {
    guard let email = session?.email else { throw SyncFailure.stale }
    var askedSpaces = false
    while true {
      askedSpaces = keys != nil
      let types =
        askedSpaces ? [DataType.nigori, DataType.iloSpace, DataType.passwords] : [DataType.nigori]
      let before = state.markers
      let response = try await send(
        SyncMessage.getUpdates(
          share: email, birthday: state.birthday, markers: types.map { ($0, before[$0] ?? []) }),
        generation)
      apply(response, asked: types)
      if response.remaining <= 0 || state.markers == before { break }
    }
    if askedSpaces, keys != nil { state.downloaded = true }
    updatePhase()
    changed()
  }

  private func apply(_ response: SyncResponse, asked: [Int]) {
    for update in response.updates {
      guard let bytes = update.nigori, let nigori = NigoriSpecifics(bytes), nigori != state.nigori
      else { continue }
      state.nigori = nigori
      if let keys, !nigori.isSetUp || nigori.keybag?.keyName != keys.defaultName {
        self.keys = nil
        try? secrets.write("keys", nil)
      }
    }
    for marker in response.markers where marker.type == DataType.nigori {
      state.markers[marker.type] = marker.token
    }
    if asked.contains(DataType.passwords) { applyPasswords(response) }
    guard let keys, asked.contains(DataType.iloSpace) else { return }
    var tags: [String: String] = [:]
    for (tag, record) in state.records { tags[record.hash] = tag }
    for (tag, change) in state.changes where change.created != nil && change.sent == true {
      tags[clientTagHash(tag: tag)] = tag
    }
    for update in response.updates where update.isSpace && update.serverTag == nil {
      guard let hash = update.hash else { continue }
      let known = tags[hash]
      if let known, let record = state.records[known], update.version <= record.version { continue }
      if update.deleted {
        guard let known else { continue }
        state.records[known] = nil
        tags[hash] = nil
        if let change = state.changes[known], change.created == nil || change.sent == true {
          state.changes[known] = nil
        }
        continue
      }
      guard let encrypted = update.encrypted, let plain = keys.decrypt(encrypted),
        let space = protoFields(plain)?.last(DataType.iloSpace)?.bytes.flatMap(protoFields),
        let parsed = space.last(1)?.bytes.flatMap(SpaceEntity.parse), parsed.entity.isValid,
        let id = parsed.entity.id, clientTagHash(tag: id) == hash
      else {
        if let known { state.records[known]?.stale = true }
        continue
      }
      state.records[id] = Record(
        serverID: update.id, version: update.version, created: update.created, hash: hash,
        entity: parsed.entity, readOnly: !parsed.understood)
      tags[hash] = id
      heard(id)
    }
    for marker in response.markers where marker.type == DataType.iloSpace {
      state.markers[marker.type] = marker.token
    }
  }

  private struct Sent {
    var tag: String
    var revision: Int
    var entity: SpaceEntity?
    var entry: CommitEntry
  }

  private func plan(_ keys: Keybag) -> [Sent] {
    var sent: [Sent] = []
    let now = protoTime()
    let tags = state.changes.keys.sorted {
      (SpaceEntity.key($0), $0) < (SpaceEntity.key($1), $1)
    }
    for tag in tags {
      guard let change = state.changes[tag] else { continue }
      let record = state.records[tag]
      let entity = effective(tag)
      if record?.writable == false || entity == record?.entity {
        state.changes[tag] = nil
        continue
      }
      var entry = CommitEntry(
        id: record?.serverID ?? UUID().uuidString.lowercased(),
        hash: record?.hash ?? clientTagHash(tag: tag), version: record?.version ?? 0,
        created: record?.created ?? now, modified: now)
      if let entity {
        if let record, Self.onlyTitle(record.entity, entity) { continue }
        guard let encrypted = keys.encrypt(CommitEntry.plaintext(entity)) else { continue }
        entry.encrypted = encrypted
      }
      sent.append(Sent(tag: tag, revision: change.revision, entity: entity, entry: entry))
    }
    return sent
  }

  private static func onlyTitle(_ known: SpaceEntity, _ now: SpaceEntity) -> Bool {
    guard now.kind == .today, known.title?.isEmpty == false else { return false }
    var same = now
    same.title = known.title
    return same == known
  }

  private func commit(_ generation: Int, last: Bool) async throws
    -> (conflicted: Bool, undone: Bool, later: Bool)
  {
    var result = (conflicted: false, undone: false, later: false)
    guard let keys, let session, settleTask == nil else { return result }
    guard Date() >= heldUntil else {
      result.later = !state.changes.isEmpty || hasPasswordWrites
      return result
    }
    let pending = plan(keys)
    var at = 0
    while at < pending.count {
      var end = min(at + 25, pending.count)
      if end < pending.count, SpaceEntity.key(pending[end].tag) == SpaceEntity.key(pending[end - 1].tag) {
        end += 1
      }
      let batch = pending[at..<end]
      at = end
      var marked = false
      for sent in batch where state.changes[sent.tag]?.created != nil && state.changes[sent.tag]?.sent != true {
        state.changes[sent.tag]?.sent = true
        marked = true
      }
      if marked { changed() }
      sending = Set(batch.map(\.tag))
      let response: SyncResponse
      do {
        response = try await send(
          SyncMessage.commit(
            share: session.email, birthday: state.birthday, cacheGUID: session.cacheGUID,
            entries: batch.map(\.entry)), generation)
      } catch {
        sending = []
        for sent in batch { rebase(sent.tag) }
        throw error
      }
      sending = []
      guard response.entries.count == batch.count else { throw ServerFailure.unexpected }
      for (sent, answer) in zip(batch, response.entries) {
        switch answer.result {
        case .success:
          if let entity = sent.entity {
            state.records[sent.tag] = Record(
              serverID: answer.id.isEmpty ? sent.entry.id : answer.id, version: answer.version,
              created: sent.entry.created, hash: sent.entry.hash, entity: entity, readOnly: false)
          } else {
            state.records[sent.tag] = nil
          }
          if state.changes[sent.tag]?.revision == sent.revision {
            state.changes[sent.tag] = nil
          } else {
            heard(sent.tag)
          }
        case .conflict where !last:
          result.conflicted = true
        case .invalid, .conflict:
          state.changes[sent.tag] = nil
          problem = Said.undone
          result.undone = true
        case .overQuota, .transient, nil:
          result.later = true
        }
      }
      for sent in batch { rebase(sent.tag) }
      changed()
    }
    let passwords = try await commitPasswords(keys, session, generation, last: last)
    result.conflicted = result.conflicted || passwords.conflicted
    result.undone = result.undone || passwords.undone
    result.later = result.later || passwords.later
    return result
  }
}
