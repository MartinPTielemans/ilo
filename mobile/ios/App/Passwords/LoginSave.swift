import Foundation
import IloSync
import Observation
import WebKit

nonisolated struct Hidden: Equatable, Sendable, CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
  let value: String

  init(_ value: String) {
    self.value = value
  }

  var description: String { "hidden" }
  var debugDescription: String { "hidden" }
  var customMirror: Mirror { Mirror(self, children: []) }
}

nonisolated struct UsedLogin: Equatable, Sendable {
  let origin: String
  var username: String
  var password: Hidden
  var mainFrame = true

  var site: URL? { URL(string: origin + "/") }
}

@Observable
final class LoginSave {
  enum Kind: Equatable { case save, update }

  enum Phase: Equatable {
    case chip(until: Date)
    case row
    case saved(until: Date)
  }

  struct Offer: Equatable {
    var login: UsedLogin
    var kind: Kind
    var phase: Phase

    var stands: Bool {
      if case .saved = phase { false } else { true }
    }
  }

  typealias Judge = (UsedLogin) -> (login: UsedLogin, kind: Kind)?

  private(set) var offer: Offer?
  @ObservationIgnored private var used: UsedLogin?
  @ObservationIgnored private var movedOn = false
  @ObservationIgnored private var sites: Set<String> = []
  @ObservationIgnored private var here: String?

  var holdsLogin: Bool { used != nil || offer.map { !$0.login.password.value.isEmpty } == true }

  func used(_ login: UsedLogin, judge: Judge) {
    used = judge(login) == nil ? nil : login
    movedOn = false
  }

  func asked(_ type: WKNavigationType) {
    if type == .linkActivated || type == .backForward || type == .reload { used = nil }
  }

  func loads() {
    used = nil
  }

  func committed(at page: URL?) {
    here = page.flatMap(LoginOffer.origin)
    if offer != nil, !(here.map(sites.contains) ?? false) { offer = nil }
    if used != nil { movedOn = true }
  }

  func heard(shows: Bool, now: Date = .now, judge: Judge) {
    if shows {
      if movedOn { used = nil }
      if case .chip = offer?.phase, offer?.login.mainFrame == true { offer = nil }
    } else if movedOn, let login = used {
      used = nil
      make(login, now, judge)
    }
  }

  func left(_ origin: String, now: Date = .now, judge: Judge) {
    guard let login = used, login.origin == origin, !movedOn else { return }
    used = nil
    make(login, now, judge)
  }

  func edited(_ origin: String) {
    if used?.origin == origin, !movedOn { used = nil }
  }

  private func make(_ login: UsedLogin, _ now: Date, _ judge: Judge) {
    guard let judged = judge(login), let here else { return }
    sites = [login.origin, here]
    offer = Offer(login: judged.login, kind: judged.kind, phase: .chip(until: now.addingTimeInterval(SaveOffer.stands)))
  }

  var next: Date? {
    switch offer?.phase {
    case .chip(let until), .saved(let until): until == .distantFuture ? nil : until
    default: nil
    }
  }

  func hold() {
    if case .chip = offer?.phase { offer?.phase = .chip(until: .distantFuture) }
  }

  func tick(now: Date = .now) {
    switch offer?.phase {
    case .chip(let until) where now >= until: offer?.phase = .row
    case .saved(let until) where now >= until: offer = nil
    default: break
    }
  }

  func putAway() {
    if case .chip = offer?.phase { offer?.phase = .row }
  }

  func forget() {
    offer = nil
  }

  func saved(now: Date = .now) {
    offer?.login.password = Hidden("")
    offer?.phase = .saved(until: now.addingTimeInterval(SaveOffer.saved))
  }
}

extension LoginSave {
  static func judge(
    _ login: UsedLogin, isPrivate: Bool, settings: Settings, passwords: (any IloPasswords)?
  ) -> (login: UsedLogin, kind: Kind)? {
    guard !isPrivate, settings.offersToSave, !settings.neverSaves.contains(login.origin), let passwords,
      !login.password.value.isEmpty, let site = login.site, LoginOffer.origin(of: site) == login.origin
    else { return nil }
    var login = login
    if login.username.isEmpty {
      let known = passwords.logins(for: site).filter { $0.isFor(site) }
      if known.count > 1 { return nil }
      if let only = known.first { login.username = only.username }
    }
    switch passwords.saving(username: login.username, password: login.password.value, on: site) {
    case .none: return nil
    case .save: return (login, .save)
    case .update: return (login, .update)
    }
  }

  static func shown(_ offer: Offer?, settings: Settings, passwords: (any IloPasswords)?) -> Offer? {
    guard let offer, settings.offersToSave, !settings.neverSaves.contains(offer.login.origin), passwords != nil else { return nil }
    return offer
  }

  static func label(for offer: Offer) -> String {
    if case .saved = offer.phase { return "Saved" }
    return offer.kind == .save ? "Save password" : "Update password"
  }

  static func detail(of offer: Offer, on page: URL?) -> String {
    let site = Site.name(of: offer.login.site)
    let username = offer.login.username
    if page.flatMap(LoginOffer.origin) == offer.login.origin { return username.isEmpty ? site : username }
    return username.isEmpty ? site : "\(site) · \(username)"
  }
}

extension WebTab {
  static func origin(of frame: WKFrameInfo) -> String? {
    let from = frame.securityOrigin
    guard from.protocol == "https" || from.protocol == "http", !from.host.isEmpty else { return nil }
    let port = from.port == 0 || from.port == (from.protocol == "https" ? 443 : 80) ? "" : ":\(from.port)"
    return "\(from.protocol)://\(from.host)\(port)"
  }

  var saveJudge: LoginSave.Judge {
    { [weak self] login in
      guard let self, let browser else { return nil }
      return LoginSave.judge(login, isPrivate: isPrivate, settings: browser.settings, passwords: browser.passwords)
    }
  }

  func heardLoginUsed(_ message: WKScriptMessage) {
    guard !isPrivate, let body = message.body as? [String: Any], let origin = Self.origin(of: message.frameInfo) else { return }
    if let password = body["password"] as? String {
      let login = UsedLogin(
        origin: origin, username: body["username"] as? String ?? "", password: Hidden(password), mainFrame: message.frameInfo.isMainFrame)
      loginSave.used(login, judge: saveJudge)
    } else if body["left"] != nil {
      loginSave.left(origin, judge: saveJudge)
    } else if body["edited"] != nil {
      loginSave.edited(origin)
    }
  }

  func saveOfferedLogin() {
    guard let browser, let offer = LoginSave.shown(loginSave.offer, settings: browser.settings, passwords: browser.passwords),
      let passwords = browser.passwords, let site = offer.login.site, !offer.login.password.value.isEmpty
    else { return }
    do {
      try passwords.save(username: offer.login.username, password: offer.login.password.value, on: site)
      loginSave.saved()
    } catch {
      loginSave.putAway()
      browser.tell("ilo couldn't save this password to your account. It's still offered in this page's menu.")
    }
  }

  func neverSaveOfferedLogin() {
    guard let offer = loginSave.offer else { return }
    browser?.settings.neverSave(for: offer.login.origin)
    loginSave.forget()
  }
}
