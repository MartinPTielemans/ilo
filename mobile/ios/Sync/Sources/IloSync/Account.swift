import CryptoKit
import Foundation
import Observation

struct Session: Codable, Equatable, Sendable {
  var server: URL
  var access: String
  var expires: Date
  var refresh: String
  var account: String
  var device: String
  var email: String
  var cacheGUID: String
}

struct Record: Codable, Equatable, Sendable {
  var serverID: String
  var version: Int64
  var created: Int64
  var hash: String
  var entity: SpaceEntity
  var readOnly: Bool
  var stale: Bool?

  var writable: Bool { !readOnly && stale != true }
}

struct Change: Codable, Equatable, Sendable {
  var created: SpaceEntity?
  var sent: Bool?
  var name: String?
  var url: String?
  var title: String?
  var page: String?
  var seen: Int64?
  var space: String?
  var position: Bytes?
  var deleted = false
  var revision = 0
}

struct SyncState: Codable, Sendable {
  var birthday = ""
  var markers: [Int: Bytes] = [:]
  var nigori: NigoriSpecifics?
  var records: [String: Record] = [:]
  var changes: [String: Change] = [:]
  var local: [String: SpaceEntity]?
  var passwords: [String: PasswordRecord]?
  var passwordWrites: [String: PasswordWrite]?
  var downloaded = false
}

enum Said {
  static let setUpFirst = "Set ilo up on a computer first: this account has nothing to read yet."
  static let removed = "This phone was signed out of the account."
  static let unexpected = "The server answered with something ilo doesn't understand."
  static let undone = "The account didn't take a change, so it was undone."
  static let passwordNotSaved = "The account didn't take a password, so it isn't saved."
  static let newer = "A newer ilo made this, and this one can't change it."
  static let wordsChanged = "The account's recovery words changed. Enter the new ones."
  static let notKept = "The phone couldn't save the account, so it may ask you to sign in again."
  static let notAPage = "Only web pages can be tabs of the account."
  static let noSignIn = "The sign-in page answered for a sign-in this phone didn't start."
  static let pairingUnreachable = "Couldn't reach the account's other devices. Use the recovery words."
  static let pairingExpired = "No other device answered in time. Ask again, or use the recovery words."
  static let pairingFailed = "Pairing didn't work. Ask again, or use the recovery words."

  static func unreachable(_ server: URL) -> String {
    "Couldn't reach \(server.host() ?? "the server")."
  }
}

@MainActor
@Observable
public final class Account: IloAccount {
  public internal(set) var phase = AccountPhase.signedOut
  public internal(set) var email = ""
  public internal(set) var server = Account.defaultServer
  public internal(set) var problem: String?
  public internal(set) var isSyncing = false
  public internal(set) var pairing = PairingState.none
  public internal(set) var spaces: [SyncedSpace] = []

  var nodes: [String: SyncedNode] = [:]
  var pinnedLists: [ListKey: [SyncedNode]] = [:]
  var todayLists: [String: [SyncedNode]] = [:]

  @ObservationIgnored let secrets: any SecretStore
  @ObservationIgnored let store: any SyncStateStore
  @ObservationIgnored let deviceName: String
  @ObservationIgnored let settle: Duration
  @ObservationIgnored let http = Server.session()
  @ObservationIgnored var wire: Wire?

  @ObservationIgnored var session: Session?
  @ObservationIgnored var keys: Keybag? {
    didSet { loginIndex = nil }
  }
  @ObservationIgnored var loginIndex: LoginIndex?
  @ObservationIgnored var hasSecret = false
  @ObservationIgnored var state = SyncState()
  @ObservationIgnored var generation = 0
  @ObservationIgnored var revision = 0
  @ObservationIgnored var signingIn: (server: URL, verifier: String, state: String, redirect: URL)?
  @ObservationIgnored var refreshing: Task<String, any Error>?

  @ObservationIgnored var syncTask: Task<Void, Never>?
  @ObservationIgnored var again = false
  @ObservationIgnored var settleTask: Task<Void, Never>?
  @ObservationIgnored var retryTask: Task<Void, Never>?
  @ObservationIgnored var retryDelay = Account.firstDelay
  @ObservationIgnored var heldUntil = Date.distantPast
  @ObservationIgnored var sending: Set<String> = []
  @ObservationIgnored var meanwhile: (@MainActor () async -> Void)?

  @ObservationIgnored var active = true
  @ObservationIgnored var socket: Socket?
  @ObservationIgnored var relayOpening = false
  @ObservationIgnored var relayOpen = false
  @ObservationIgnored var relayUp: Date?
  @ObservationIgnored var relayDelay = Account.firstDelay
  @ObservationIgnored var relayRetry: Task<Void, Never>?
  @ObservationIgnored var ask: PairingAsk?

  static let firstDelay = Duration.seconds(2)
  static let longestDelay = Duration.seconds(300)

  public static let defaultServer = URL(string: "https://sync.wovenbrowser.com")!

  public init(
    secrets: any SecretStore, state: any SyncStateStore, deviceName: String = "ilo on iPhone",
    settle: Duration = .seconds(1)
  ) {
    self.secrets = secrets
    self.store = state
    self.deviceName = deviceName
    self.settle = settle
    watchForeground()
    guard let session = secrets.read("session").flatMap({ try? JSONDecoder().decode(Session.self, from: $0) })
    else {
      try? state.erase()
      return
    }
    guard state.isMarked else {
      for name in ["session", "secret", "keys"] { try? secrets.write(name, nil) }
      try? state.erase()
      return
    }
    self.session = session
    email = session.email
    server = session.server
    hasSecret = secrets.read("secret") != nil
    keys = secrets.read("keys").flatMap { try? JSONDecoder().decode(Keybag.self, from: $0) }
    self.state = state.load().flatMap { try? JSONDecoder().decode(SyncState.self, from: $0) } ?? SyncState()
    revision = self.state.changes.values.map(\.revision).max() ?? 0
    if self.state.passwords?.values.contains(where: { $0.id == nil }) == true {
      self.state.markers[DataType.passwords] = nil
    }
    updatePhase()
    rebuild()
    start()
  }

  func updatePhase() {
    if session == nil {
      phase = .signedOut
    } else if keys == nil {
      phase = hasSecret ? .starting : .needsSecret
    } else {
      phase = state.downloaded ? .ready : .starting
    }
  }

  private func start() {
    refreshAhead()
    openRelay()
    requestSync()
  }

  func refreshAhead() {
    Task { [weak self] in _ = try? await self?.accessToken(margin: 600) }
  }

  var api: Server? {
    session.map { Server(base: $0.server, session: http, wire: wire) }
  }

  public func beginSignIn(server: URL) -> SignInPage {
    let api = Server(base: server, session: http)
    let verifier = randomBytes(32).base64URL
    let state = randomBytes(16).base64URL
    let redirect = api.url("/signed-in")
    signingIn = (server, verifier, state, redirect)
    let page = api.url(
      "/authorize",
      query: [
        ("response_type", "code"), ("client_id", "ilo"), ("redirect_uri", redirect.absoluteString),
        ("scope", "openid email offline_access"), ("state", state),
        ("code_challenge", Bytes(SHA256.hash(data: Bytes(verifier.utf8))).base64URL),
        ("code_challenge_method", "S256"),
      ])
    return SignInPage(url: page, redirect: redirect)
  }

  public func finishSignIn(redirect: URL) async throws {
    let items = URLComponents(url: redirect, resolvingAgainstBaseURL: false)?.queryItems ?? []
    func item(_ name: String) -> String? { items.first { $0.name == name }?.value }
    guard let signingIn, item("state") == signingIn.state else {
      throw AccountError.server(Said.noSignIn)
    }
    self.signingIn = nil
    guard let code = item("code") else {
      throw AccountError.server(item("error_description") ?? Said.unexpected)
    }
    let tokens: Tokens
    do {
      tokens = try await Server(base: signingIn.server, session: http).token([
        ("grant_type", "authorization_code"), ("client_id", "ilo"), ("code", code),
        ("redirect_uri", signingIn.redirect.absoluteString), ("code_verifier", signingIn.verifier),
        ("device_name", deviceName),
      ])
    } catch ServerFailure.unreachable {
      throw AccountError.server(Said.unreachable(signingIn.server))
    } catch {
      throw AccountError.server(Said.unexpected)
    }
    forget()
    do {
      try store.mark()
    } catch {
      problem = Said.notKept
    }
    keep(
      Session(
        server: signingIn.server, access: tokens.access, expires: tokens.expires,
        refresh: tokens.refresh, account: tokens.account, device: tokens.device,
        email: tokens.email, cacheGUID: Data(randomBytes(16)).base64EncodedString()))
    email = tokens.email
    server = signingIn.server
    updatePhase()
    start()
    await refresh()
  }

  public func signOut() async {
    guard let session, let api else { return }
    forget()
    await api.revoke(session.refresh)
  }

  func forget() {
    generation += 1
    settleTask?.cancel()
    settleTask = nil
    retryTask?.cancel()
    retryTask = nil
    refreshing = nil
    closeRelay()
    endPairing()
    session = nil
    keys = nil
    hasSecret = false
    state = SyncState()
    loginIndex = nil
    signingIn = nil
    for name in ["session", "secret", "keys"] { try? secrets.write(name, nil) }
    try? store.erase()
    email = ""
    problem = nil
    pairing = .none
    isSyncing = false
    retryDelay = Self.firstDelay
    heldUntil = .distantPast
    updatePhase()
    rebuild()
  }

  func keep(_ session: Session) {
    do {
      try secrets.write("session", JSONEncoder().encode(session))
    } catch {
      problem = Said.notKept
    }
    self.session = session
  }

  func accessToken(refused: String? = nil, margin: Double = 60) async throws -> String {
    guard let session, let api else { throw AccountError.signedOut }
    if session.access != refused, session.expires.timeIntervalSinceNow > margin {
      return session.access
    }
    if let refreshing { return try await refreshing.value }
    guard active else { throw SyncFailure.background }
    let generation = self.generation
    let task = Task { [weak self] () throws -> String in
      let result: Result<Tokens, any Error>
      do {
        result = .success(
          try await api.token([
            ("grant_type", "refresh_token"), ("client_id", "ilo"), ("refresh_token", session.refresh),
          ]))
      } catch {
        result = .failure(error)
      }
      guard let self, generation == self.generation, var session = self.session else {
        throw AccountError.signedOut
      }
      self.refreshing = nil
      switch result {
      case .success(let tokens):
        guard tokens.account == session.account else { throw ServerFailure.unexpected }
        session.access = tokens.access
        session.refresh = tokens.refresh
        session.expires = tokens.expires
        session.email = tokens.email
        self.keep(session)
        self.email = tokens.email
        return tokens.access
      case .failure(ServerFailure.refused):
        self.forget()
        self.problem = Said.removed
        throw AccountError.signedOut
      case .failure(let error):
        throw error
      }
    }
    refreshing = task
    return try await task.value
  }

  public nonisolated static func recoveryWords(startingWith prefix: String) -> [String] {
    RecoveryWords.starting(with: prefix)
  }

  public func enterRecoveryWords(_ words: String) async throws {
    guard session != nil else { throw AccountError.signedOut }
    guard let secret = RecoveryWords.secret(from: words) else { throw AccountError.wrongWords }
    if state.nigori == nil { await refresh() }
    guard session != nil else { throw AccountError.signedOut }
    guard let nigori = state.nigori else {
      throw AccountError.server(problem ?? Said.unexpected)
    }
    guard nigori.isSetUp else {
      problem = Said.setUpFirst
      throw AccountError.server(Said.setUpFirst)
    }
    guard await takeSecret(secret) else { throw AccountError.wrongWords }
    await refresh()
  }

  func takeSecret(_ secret: Bytes) async -> Bool {
    guard let nigori = state.nigori, secret.count == RecoveryWords.secretLength else { return false }
    let generation = self.generation
    let passphrase = RecoveryWords.words(for: secret)
    let keys = await Task.detached(priority: .userInitiated) { nigori.open(passphrase: passphrase) }.value
    guard generation == self.generation, let keys else { return false }
    do {
      try secrets.write("secret", Data(secret))
      try secrets.write("keys", JSONEncoder().encode(keys))
    } catch {
      problem = Said.notKept
    }
    self.keys = keys
    hasSecret = true
    updatePhase()
    requestSync()
    return true
  }

  struct ListKey: Hashable {
    var space: String
    var folder: String?
  }

  public func pinned(in space: String, folder: String?) -> [SyncedNode] {
    pinnedLists[ListKey(space: space, folder: folder)] ?? []
  }

  public func today(in space: String) -> [SyncedNode] {
    todayLists[space] ?? []
  }

  public func node(_ id: String) -> SyncedNode? {
    nodes[id]
  }

  public func isOnlyHere(_ id: String) -> Bool {
    state.local?[id] != nil
  }
}
