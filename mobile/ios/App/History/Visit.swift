import Foundation

nonisolated struct Visit: Equatable, Sendable {
  var url: URL
  var title: String
  var time: Int64
  var typed: Bool
  var device: String

  var date: Date {
    Date(timeIntervalSince1970: Double(time) / 1_000_000)
  }

  static func time(of date: Date) -> Int64 {
    Int64((date.timeIntervalSince1970 * 1_000_000).rounded(.down))
  }

  static let longestAddress = 2048

  static func keeps(_ url: URL) -> Bool {
    guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return false }
    guard url.user(percentEncoded: true) == nil, url.password(percentEncoded: true) == nil else { return false }
    return url.absoluteString.utf8.count <= longestAddress
  }

  static func folded(_ text: String) -> String {
    text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
  }
}
