import Foundation

final class Socket: Sendable {
  let task: URLSessionWebSocketTask

  init(_ task: URLSessionWebSocketTask) {
    self.task = task
  }

  deinit {
    task.cancel(with: .goingAway, reason: nil)
  }
}

struct PairingAsk {
  var keys = PairingRequest()
  var sent = false
  var id: String?
  var approver: Bytes?
  var expiry: Task<Void, Never>?
}

extension Account {
  func watchForeground() {
    #if os(iOS)
      for (name, active) in [
        ("UIApplicationDidBecomeActiveNotification", true),
        ("UIApplicationDidEnterBackgroundNotification", false),
      ] {
        NotificationCenter.default.addObserver(
          forName: Notification.Name(name), object: nil, queue: .main
        ) { [weak self] _ in
          MainActor.assumeIsolated { self?.setActive(active) }
        }
      }
    #endif
  }

  func setActive(_ active: Bool) {
    guard active != self.active else { return }
    self.active = active
    if active {
      refreshAhead()
      openRelay()
      if !state.changes.isEmpty { requestSync() }
    } else {
      closeRelay()
      failPairing(Said.pairingExpired, ifSent: true)
      if settleTask != nil {
        settleTask?.cancel()
        settleTask = nil
        requestSync()
      }
    }
  }

  func openRelay() {
    guard session != nil, active, socket == nil, !relayOpening else { return }
    relayOpening = true
    relayRetry?.cancel()
    relayRetry = nil
    let generation = self.generation
    Task { [weak self] in
      let token = try? await self?.accessToken()
      guard let self else { return }
      self.relayOpening = false
      guard generation == self.generation, self.active, let api = self.api else { return }
      guard let token else {
        self.retryRelay()
        return
      }
      var request = URLRequest(url: api.relay)
      request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
      let socket = Socket(self.http.webSocketTask(with: request))
      self.socket = socket
      socket.task.resume()
      self.listen(to: socket.task)
    }
  }

  private func listen(to task: URLSessionWebSocketTask) {
    Task { [weak self] in
      while true {
        do {
          let message = try await task.receive()
          guard let self, self.socket?.task === task else { return }
          if case .string(let text) = message { self.relayFrame(text) }
        } catch {
          self?.relayClosed(task)
          return
        }
      }
    }
  }

  func closeRelay() {
    relayRetry?.cancel()
    relayRetry = nil
    socket = nil
    relayOpen = false
    relayUp = nil
    relayDelay = Self.firstDelay
  }

  private func relayClosed(_ task: URLSessionWebSocketTask) {
    guard socket?.task === task else { return }
    socket = nil
    relayOpen = false
    if let relayUp, Date().timeIntervalSince(relayUp) >= 30 { relayDelay = Self.firstDelay }
    relayUp = nil
    failPairing(Said.pairingExpired, ifSent: true)
    let refused =
      task.closeCode.rawValue == 4001 || (task.response as? HTTPURLResponse)?.statusCode == 401
    guard refused, let access = session?.access else {
      retryRelay()
      return
    }
    Task { [weak self] in
      _ = try? await self?.accessToken(refused: access)
      self?.retryRelay()
    }
  }

  private func retryRelay() {
    guard session != nil, active, socket == nil else { return }
    let delay = relayDelay
    relayDelay = min(relayDelay * 2, Self.longestDelay)
    relayRetry?.cancel()
    relayRetry = Task { [weak self] in
      try? await Task.sleep(for: delay)
      guard !Task.isCancelled, let self else { return }
      self.relayRetry = nil
      self.openRelay()
    }
  }

  private func relaySend(_ frame: [String: String]) {
    guard relayOpen, let socket, let data = try? JSONEncoder().encode(frame) else { return }
    socket.task.send(.string(String(decoding: data, as: UTF8.self))) { _ in }
  }

  private func relayFrame(_ text: String) {
    guard let frame = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any],
      let type = frame["type"] as? String
    else { return }
    let id = frame["pairing"] as? String
    switch type {
    case "hello":
      relayOpen = true
      relayUp = Date()
      requestSync()
      sendPairingRequest()
    case "changed":
      requestSync()
    case "pair_requested":
      guard let id, ask?.sent == true, ask?.id == nil else { return }
      ask?.id = id
      var left = 300.0
      if let expires = frame["expires_at"] as? Double {
        left = min(max(expires - Date().timeIntervalSince1970, 0), 300)
      }
      expirePairing(after: .seconds(left), saying: Said.pairingExpired)
    case "pair_accept":
      guard let id, id == ask?.id,
        let approver = (frame["public_key"] as? String).flatMap(Bytes.init(base64URL:)),
        approver.count == 32, let keys = ask?.keys
      else { return }
      guard ask?.approver == nil else {
        relaySend(["type": "pair_cancel", "pairing": id])
        failPairing(Said.pairingFailed)
        return
      }
      ask?.approver = approver
      pairing = .waiting(code: keys.code(approver: approver))
      relaySend(["type": "pair_reveal", "pairing": id, "public_key": keys.publicKey.base64URL])
    case "pair_sealed":
      guard let id, id == ask?.id, let ask else { return }
      let secret = (frame["sealed"] as? String).flatMap(Bytes.init(base64URL:)).flatMap { sealed in
        ask.approver.flatMap { ask.keys.open(sealed: sealed, approver: $0, pairing: id) }
      }
      endPairing()
      guard let secret else {
        failPairing(Said.pairingFailed)
        return
      }
      Task { [weak self] in
        let opened = await self?.takeSecret(secret)
        self?.pairing = .none
        if opened == false { self?.problem = Said.pairingFailed }
      }
    case "pair_closed":
      guard let id, id == ask?.id else { return }
      if frame["reason"] as? String == "cancelled" {
        endPairing()
        pairing = .refused
      } else {
        failPairing(Said.pairingExpired)
      }
    case "error":
      guard let ask, ask.id == nil || ask.id == id else { return }
      failPairing(Said.pairingFailed)
    default:
      break
    }
  }

  public func requestPairing() async {
    guard session != nil, keys == nil else { return }
    if state.nigori == nil { await refresh() }
    guard state.nigori?.isSetUp == true else {
      problem = Said.setUpFirst
      return
    }
    endPairing()
    ask = PairingAsk()
    pairing = .waiting(code: "")
    problem = nil
    expirePairing(after: .seconds(30), saying: Said.pairingUnreachable)
    openRelay()
    sendPairingRequest()
  }

  public func cancelPairing() {
    if let id = ask?.id { relaySend(["type": "pair_cancel", "pairing": id]) }
    endPairing()
    pairing = .none
  }

  private func sendPairingRequest() {
    guard relayOpen, let ask, !ask.sent else { return }
    self.ask?.sent = true
    relaySend([
      "type": "pair_request", "commitment": ask.keys.commitment.base64URL, "name": deviceName,
      "os": "iOS",
    ])
  }

  private func expirePairing(after delay: Duration, saying why: String) {
    ask?.expiry?.cancel()
    ask?.expiry = Task { [weak self] in
      try? await Task.sleep(for: delay)
      guard !Task.isCancelled, let self else { return }
      if let id = self.ask?.id { self.relaySend(["type": "pair_cancel", "pairing": id]) }
      self.failPairing(why)
    }
  }

  func endPairing() {
    ask?.expiry?.cancel()
    ask = nil
  }

  private func failPairing(_ why: String, ifSent: Bool = false) {
    guard ask != nil || !ifSent, !ifSent || ask?.sent == true else { return }
    endPairing()
    pairing = .none
    problem = why
  }
}
