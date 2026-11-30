import Foundation

struct PasswordRecord: Codable, Equatable, Sendable {
  var version: Int64
  var encrypted: EncryptedData
  var id: String?
  var created: Int64?
}

struct PasswordForm: Equatable {
  var scheme = 0
  var realm = ""
  var username = ""
  var password = ""
  var blocked = false
  var federation = ""
  var created: Int64 = 0
  var used: Int64 = 0

  init?(_ bytes: Bytes) {
    guard let fields = protoFields(bytes) else { return nil }
    for field in fields {
      switch (field.number, field.value) {
      case (1, .varint(let value)): scheme = Int(truncatingIfNeeded: value)
      case (2, .bytes): realm = field.string ?? ""
      case (6, .bytes): username = field.string ?? ""
      case (8, .bytes): password = field.string ?? ""
      case (11, .varint(let value)): created = Int64(bitPattern: value)
      case (12, .varint(let value)): blocked = value != 0
      case (17, .bytes): federation = field.string ?? ""
      case (18, .varint(let value)): used = Int64(bitPattern: value)
      default: break
      }
    }
  }

  var fills: Bool {
    scheme == 0 && !blocked && !password.isEmpty && federation.isEmpty
      && (realm.hasPrefix("https://") || realm.hasPrefix("http://"))
  }

  static func realm(of page: URL) -> String? {
    guard let scheme = page.scheme?.lowercased(), scheme == "https" || scheme == "http",
      var host = page.host(percentEncoded: true)?.lowercased(), !host.isEmpty
    else { return nil }
    if host.contains(":"), !host.hasPrefix("[") { host = "[\(host)]" }
    let port = page.port.flatMap { $0 == (scheme == "https" ? 443 : 80) ? nil : ":\($0)" } ?? ""
    return "\(scheme)://\(host)\(port)/"
  }
}

extension SavedLogin {
  public func isFor(_ page: URL?) -> Bool {
    page.flatMap(PasswordForm.realm) == realm
  }

  public var origin: String {
    realm.hasSuffix("/") ? String(realm.dropLast()) : realm
  }
}

extension Account: IloPasswords {
  func applyPasswords(_ response: SyncResponse) {
    var passwords = state.passwords ?? [:]
    for update in response.updates where update.serverTag == nil {
      guard let hash = update.hash else { continue }
      if update.deleted {
        passwords[hash] = nil
        continue
      }
      guard update.isPassword else { continue }
      if let known = passwords[hash], update.version <= known.version, known.id != nil { continue }
      passwords[hash] = update.password.map {
        PasswordRecord(version: update.version, encrypted: $0, id: update.id, created: update.created)
      }
    }
    if passwords != state.passwords ?? [:] {
      state.passwords = passwords
      loginIndex = nil
    }
    for marker in response.markers where marker.type == DataType.passwords {
      state.markers[marker.type] = marker.token
    }
  }

  struct IndexedLogin {
    var id: String
    var username: String
    var used: Int64
  }

  struct LoginIndex {
    var logins: [String: [IndexedLogin]] = [:]
    var never: Set<String> = []
  }

  func form(_ hash: String) -> PasswordForm? {
    login(hash).flatMap { keys?.decrypt($0) }.flatMap(PasswordForm.init)
  }

  func index() -> LoginIndex {
    if let loginIndex { return loginIndex }
    var found = LoginIndex()
    for hash in Set((state.passwords ?? [:]).keys).union((state.passwordWrites ?? [:]).keys) {
      guard let form = form(hash) else { continue }
      if form.scheme == 0, form.blocked { found.never.insert(form.realm) }
      guard form.fills else { continue }
      found.logins[form.realm, default: []].append(
        IndexedLogin(id: hash, username: form.username, used: max(form.used, form.created)))
    }
    for (realm, logins) in found.logins {
      var seen: Set<String> = []
      found.logins[realm] = logins.sorted { ($0.used, $0.id) > ($1.used, $1.id) }.filter {
        seen.insert($0.username).inserted
      }
    }
    loginIndex = found
    return found
  }

  public func logins(for page: URL) -> [SavedLogin] {
    guard phase == .ready, let realm = PasswordForm.realm(of: page) else { return [] }
    return (index().logins[realm] ?? []).map { SavedLogin(id: $0.id, username: $0.username, realm: realm) }
  }

  public func password(for login: SavedLogin) throws -> String {
    guard phase == .ready, let form = form(login.id), form.fills, form.realm == login.realm,
      form.username == login.username
    else { throw SavedLoginError.gone }
    return form.password
  }
}
