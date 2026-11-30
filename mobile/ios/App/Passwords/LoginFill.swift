import IloSync
import LocalAuthentication
import WebKit

enum LoginResult: Equatable {
  case filled
  case notConfirmed
  case noPasscode
  case moved
  case gone
}

enum DeviceOwner {
  enum Answer { case confirmed, refused, noPasscode }

  static func confirm(_ reason: String) async -> Answer {
    let context = LAContext()
    var error: NSError?
    guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &error) else {
      return error?.code == LAError.passcodeNotSet.rawValue ? .noPasscode : .refused
    }
    let confirmed = (try? await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)) ?? false
    return confirmed ? .confirmed : .refused
  }
}

extension WebTab {
  func heardLogin(_ message: WKScriptMessage) {
    guard let shows = message.body as? Bool else { return }
    let from = message.frameInfo.securityOrigin
    let port = from.port == 0 || from.port == (from.protocol == "https" ? 443 : 80) ? "" : ":\(from.port)"
    let origin = "\(from.protocol)://\(from.host)\(port)"
    loginState.heard(shows: shows, mainFrame: message.frameInfo.isMainFrame, origin: origin, page: committedURL)
    if message.frameInfo.isMainFrame, committedURL.flatMap(LoginOffer.origin) == origin { loginSave.heard(shows: shows, judge: saveJudge) }
  }

  func fill(_ login: SavedLogin, from passwords: any IloPasswords) async -> LoginResult {
    let tapped = committedURL
    guard LoginOffer.mayFill(login, tapped: tapped, now: tapped) else { return .moved }
    switch await DeviceOwner.confirm("Fill in your saved password for \(Site.name(of: tapped)).") {
    case .confirmed: break
    case .refused: return .notConfirmed
    case .noPasscode: return .noPasscode
    }
    guard LoginOffer.mayFill(login, tapped: tapped, now: committedURL) else { return .moved }
    guard let password = try? passwords.password(for: login) else { return .gone }
    loginState.fills()
    let said = try? await webView.callAsyncJavaScript(
      "return iloLogin.fill(origin, username, password)",
      arguments: ["origin": login.origin, "username": login.username, "password": password], in: nil,
      contentWorld: .defaultClient)
    switch said as? String {
    case "filled":
      loginState.fills()
      loginState.putAwayOffer()
      return .filled
    case "moved": return .moved
    default: return .gone
    }
  }
}
