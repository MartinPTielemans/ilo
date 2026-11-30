import Foundation

nonisolated enum TrackingParameters {
  static let names: Set<String> = [
    "__hsfp", "__hssc", "__hstc", "__s", "_hsenc", "_openstat", "dclid", "fbclid", "gbraid", "gclid", "hsctatracking",
    "mc_eid", "mkt_tok", "msclkid", "oly_anon_id", "oly_enc_id", "twclid", "vero_id", "wbraid", "wickedid", "yclid",
    "ysclid",
  ]
  static let prefix = "utm_"

  static func tracks(_ name: String) -> Bool {
    let name = name.lowercased()
    return names.contains(name) || name.hasPrefix(prefix)
  }

  static func stripped(_ url: URL) -> URL? {
    guard ["http", "https"].contains(url.scheme?.lowercased()) else { return nil }
    let whole = written(url)
    let fragment = whole.firstIndex(of: "#") ?? whole.endIndex
    guard let mark = whole[..<fragment].firstIndex(of: "?") else { return nil }
    let pairs = whole[whole.index(after: mark)..<fragment].split(separator: "&", omittingEmptySubsequences: false)
    let kept = pairs.filter { pair in
      let name = pair.prefix { $0 != "=" }
      return !tracks(name.removingPercentEncoding ?? String(name))
    }
    guard kept.count < pairs.count else { return nil }
    let clean = whole[..<mark] + (kept.isEmpty ? "" : "?" + kept.joined(separator: "&")) + whole[fragment...]
    return address(String(clean))
  }

  static func written(_ url: URL) -> String {
    let address = url.absoluteURL as CFURL
    var bytes = [UInt8](repeating: 0, count: max(CFURLGetBytes(address, nil, 0), 0))
    let count = CFURLGetBytes(address, &bytes, bytes.count)
    return count > 0 ? String(decoding: bytes[..<count], as: UTF8.self) : url.absoluteString
  }

  static func address(_ text: String) -> URL? {
    let bytes = Array(text.utf8)
    return CFURLCreateWithBytes(nil, bytes, bytes.count, CFStringBuiltInEncodings.UTF8.rawValue, nil) as URL?
  }

  static func stripped(_ url: URL, followedFrom page: URL?) -> URL? {
    func document(_ url: URL) -> Substring { url.absoluteString.prefix { $0 != "#" } }
    if let page, document(url) == document(page) { return nil }
    return stripped(url)
  }
}
