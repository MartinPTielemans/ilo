import Foundation

final class ChallengeAnswer {
  typealias Handler = @MainActor @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void

  private var handler: Handler?

  init(_ handler: @escaping Handler) {
    self.handler = handler
  }

  func give(_ disposition: URLSession.AuthChallengeDisposition, _ credential: URLCredential? = nil) {
    let handler = handler
    self.handler = nil
    handler?(disposition, credential)
  }

  isolated deinit {
    handler?(.cancelAuthenticationChallenge, nil)
  }
}

final class SiteSignIn: Identifiable {
  nonisolated struct Door: Hashable, Sendable {
    var host: String
    var port: Int
    var realm: String?
    var method: String
    var isProxy: Bool

    init(_ space: URLProtectionSpace) {
      host = space.host.lowercased()
      port = space.port
      realm = space.realm
      method = space.authenticationMethod
      isProxy = space.isProxy()
    }
  }

  let door: Door
  let page: String?
  let unencrypted: Bool
  let wrong: Bool
  let name: String

  private var answers: [ChallengeAnswer]

  init(_ challenge: URLAuthenticationChallenge, on page: URL?, name: String, answer: ChallengeAnswer) {
    let space = challenge.protectionSpace
    door = Door(space)
    let own = page?.host().map { Site.registrableDomain(of: $0) == Site.registrableDomain(of: space.host) } ?? true
    self.page = own || space.isProxy() ? nil : Site.name(of: page)
    unencrypted = !space.receivesCredentialSecurely
    wrong = challenge.previousFailureCount > 0
    self.name = name
    answers = [answer]
  }

  var host: String { door.host }

  var realm: String? {
    guard let realm = door.realm else { return nil }
    let plain = realm.unicodeScalars.filter { !CharacterSet.controlCharacters.contains($0) && !CharacterSet.newlines.contains($0) }
    let words = String(String.UnicodeScalarView(plain)).trimmingCharacters(in: .whitespaces)
    guard !words.isEmpty, words.lowercased() != host else { return nil }
    return words.count > Self.realmLength ? words.prefix(Self.realmLength) + "…" : words
  }

  static let realmLength = 60

  func add(_ answer: ChallengeAnswer) {
    answers.append(answer)
  }

  func give(_ disposition: URLSession.AuthChallengeDisposition, _ credential: URLCredential? = nil) {
    let answers = answers
    self.answers = []
    for answer in answers { answer.give(disposition, credential) }
  }
}
