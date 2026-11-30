import Foundation

nonisolated enum Site {
  static func same(_ a: URL, _ b: URL) -> Bool {
    guard let a = a.host(), let b = b.host() else { return false }
    return registrableDomain(of: a) == registrableDomain(of: b)
  }

  static func registrableDomain(of host: String) -> String {
    var host = host.lowercased()
    if host.hasSuffix(".") { host.removeLast() }
    let labels = host.split(separator: ".").map(String.init)
    guard labels.count > 2, !host.contains(":"), !labels.allSatisfy({ UInt8($0) != nil }) else { return host }

    let lastTwo = labels.suffix(2).joined(separator: ".")
    let suffixLabels =
      if hosting.contains(lastTwo) || (labels[labels.count - 1].count == 2 && secondLevel.contains(labels[labels.count - 2])) {
        2
      } else {
        1
      }
    return labels.suffix(suffixLabels + 1).joined(separator: ".")
  }

  static func name(of url: URL?) -> String {
    guard let host = url?.host() else { return "" }
    return host.hasPrefix("www.") ? String(host.dropFirst(4)) : host
  }

  private static let secondLevel: Set<String> = [
    "co", "com", "org", "net", "ac", "gov", "edu", "or", "ne", "go", "gob", "nom", "mil", "ltd", "plc", "me", "sch",
  ]

  private static let hosting: Set<String> = [
    "github.io", "gitlab.io", "pages.dev", "workers.dev", "vercel.app", "netlify.app", "herokuapp.com",
    "web.app", "firebaseapp.com", "blogspot.com", "appspot.com", "azurewebsites.net", "cloudfront.net",
    "fly.dev", "onrender.com", "readthedocs.io",
  ]
}
