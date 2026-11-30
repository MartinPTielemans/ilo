import Foundation
import Observation

public struct SyncedSpace: Identifiable, Hashable, Sendable {
  public let id: String
  public var name: String
  public var color: UInt32?
  public var icon: String
  public var theme: String

  public init(id: String, name: String, color: UInt32? = nil, icon: String = "", theme: String = "") {
    self.id = id
    self.name = name
    self.color = color
    self.icon = icon
    self.theme = theme
  }
}

public struct SyncedNode: Identifiable, Hashable, Sendable {
  public enum Kind: Sendable { case pin, folder, today }

  public let id: String
  public var kind: Kind
  public var space: String
  public var parent: String?
  public var name: String
  public var url: URL?
  public var title: String
  public var icon: String
  public var seen: Date?

  public init(
    id: String, kind: Kind, space: String, parent: String? = nil, name: String = "", url: URL? = nil,
    title: String = "", icon: String = "", seen: Date? = nil
  ) {
    self.id = id
    self.kind = kind
    self.space = space
    self.parent = parent
    self.name = name
    self.url = url
    self.title = title
    self.icon = icon
    self.seen = seen
  }

  public var label: String {
    if !name.isEmpty { return name }
    if !title.isEmpty { return title }
    return url?.host() ?? ""
  }
}

public enum AccountPhase: Equatable, Sendable {
  case signedOut
  case needsSecret
  case starting
  case ready
}

public struct SignInPage: Equatable, Sendable {
  public let url: URL
  public let redirect: URL

  public init(url: URL, redirect: URL) {
    self.url = url
    self.redirect = redirect
  }
}

public enum PairingState: Equatable, Sendable {
  case none
  case waiting(code: String)
  case refused
}

public enum AccountError: Error, Equatable, Sendable {
  case server(String)
  case wrongWords
  case signedOut
}

@MainActor
public protocol IloAccount: AnyObject, Observable {
  var phase: AccountPhase { get }
  var email: String { get }
  var server: URL { get }
  var problem: String? { get }
  var isSyncing: Bool { get }
  var pairing: PairingState { get }

  var spaces: [SyncedSpace] { get }
  func pinned(in space: String, folder: String?) -> [SyncedNode]
  func today(in space: String) -> [SyncedNode]
  func node(_ id: String) -> SyncedNode?
  func isOnlyHere(_ id: String) -> Bool

  static var defaultServer: URL { get }
  func beginSignIn(server: URL) -> SignInPage
  func finishSignIn(redirect: URL) async throws
  func enterRecoveryWords(_ words: String) async throws
  nonisolated static func recoveryWords(startingWith prefix: String) -> [String]
  func requestPairing() async
  func cancelPairing()
  func signOut() async
  func refresh() async

  @discardableResult func openToday(url: URL, title: String, in space: String) -> SyncedNode
  func updateToday(_ id: String, url: URL, title: String)
  func sawToday(_ id: String)
  func closeToday(_ id: String)
  @discardableResult func pin(today id: String) -> SyncedNode?
  @discardableResult func unpin(_ id: String) -> SyncedNode?
  @discardableResult func move(_ id: String, to space: String) -> SyncedNode?
  func rename(_ id: String, to name: String)
}

public struct SavedLogin: Identifiable, Hashable, Sendable {
  public let id: String
  public let username: String
  public let realm: String

  public init(id: String, username: String, realm: String) {
    self.id = id
    self.username = username
    self.realm = realm
  }
}

public enum SavedLoginError: Error, Equatable, Sendable {
  case gone
  case notSaved
}

public enum LoginSaving: Equatable, Sendable {
  case none
  case save
  case update
}

@MainActor
public protocol IloPasswords: AnyObject {
  func logins(for page: URL) -> [SavedLogin]
  func password(for login: SavedLogin) throws -> String
  func saving(username: String, password: String, on site: URL) -> LoginSaving
  func save(username: String, password: String, on site: URL) throws
}

extension IloAccount {
  public func isOnlyHere(_ id: String) -> Bool { false }
}
