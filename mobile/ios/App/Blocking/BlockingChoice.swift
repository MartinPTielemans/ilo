import Foundation

nonisolated struct BlockingChoice: Equatable, Sendable {
  var isOn = true
  var sitesOff: Set<String> = []

  static func site(of url: URL?) -> String? {
    guard let url, ["http", "https"].contains(url.scheme?.lowercased()), let host = url.host(), !host.isEmpty else { return nil }
    return Site.registrableDomain(of: host)
  }

  func blocks(_ url: URL?) -> Bool {
    guard isOn else { return false }
    guard let site = Self.site(of: url) else { return true }
    return !sitesOff.contains(site)
  }

  mutating func set(_ blocks: Bool, at url: URL?) {
    guard let site = Self.site(of: url) else { return }
    if blocks {
      sitesOff.remove(site)
    } else {
      sitesOff.insert(site)
    }
  }
}
