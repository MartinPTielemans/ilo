import Foundation
import IloSync
import Observation

protocol PasswordSource {
  var passwords: (any IloPasswords)? { get }
}

extension Browser {
  var passwords: (any IloPasswords)? {
    (account as? any PasswordSource)?.passwords ?? (account as? any IloPasswords)
  }
}

@Observable
final class LoginState {
  private(set) var showsField = false
  private(set) var putAway = false
  @ObservationIgnored private(set) var filled = false

  func heard(shows: Bool, mainFrame: Bool, origin: String, page: URL?) {
    guard mainFrame, let page, LoginOffer.origin(of: page) == origin else { return }
    showsField = shows
  }

  func committed() {
    showsField = false
    putAway = false
    filled = false
  }

  func putAwayOffer() {
    putAway = true
  }

  func fills() {
    filled = true
  }
}

nonisolated enum LoginOffer {
  @MainActor
  static func logins(shows: Bool, putAway: Bool, enabled: Bool, page: URL?, from passwords: (any IloPasswords)?) -> [SavedLogin] {
    guard enabled, shows, !putAway, let page, let passwords else { return [] }
    return passwords.logins(for: page).filter { $0.isFor(page) }
  }

  static func origin(of page: URL) -> String? {
    guard let scheme = page.scheme?.lowercased(), scheme == "https" || scheme == "http",
      var host = page.host(percentEncoded: true)?.lowercased(), !host.isEmpty
    else { return nil }
    if host.contains(":"), !host.hasPrefix("[") { host = "[\(host)]" }
    let port = page.port.flatMap { $0 == (scheme == "https" ? 443 : 80) ? nil : ":\($0)" } ?? ""
    return "\(scheme)://\(host)\(port)"
  }

  static func mayFill(_ login: SavedLogin, tapped: URL?, now: URL?) -> Bool {
    login.isFor(tapped) && login.isFor(now)
  }

  static func label(for logins: [SavedLogin]) -> String {
    guard let first = logins.first else { return "" }
    if logins.count > 1 { return "\(logins.count) saved sign-ins" }
    return first.username.isEmpty ? "Sign in with saved password" : "Sign in as \(first.username)"
  }

  static func name(of login: SavedLogin) -> String {
    login.username.isEmpty ? "No username" : login.username
  }
}
