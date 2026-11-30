import Compression
import Foundation
import PassKit

nonisolated enum Handed: Equatable, Sendable {
  case invite
  case pass

  static let most: Int64 = 150_000_000

  init?(type: String?, name: String) {
    let kind = (name as NSString).pathExtension.lowercased()
    switch type?.lowercased() {
    case "text/calendar": self = .invite
    case "application/vnd.apple.pkpass", "application/vnd.apple.pkpasses": self = .pass
    case nil, "", "application/octet-stream", "binary/octet-stream", "application/zip", "application/x-zip-compressed":
      switch kind {
      case "ics": self = .invite
      case "pkpass", "pkpasses": self = .pass
      default: return nil
      }
    default: return nil
    }
  }

  func named(_ name: String) -> String {
    let kind = (name as NSString).pathExtension.lowercased()
    switch self {
    case .invite: return kind == "ics" ? name : name + ".ics"
    case .pass: return kind == "pkpass" || kind == "pkpasses" ? name : name + ".pkpass"
    }
  }
}

enum Passes {
  static func read(_ file: URL) -> [PKPass] {
    guard let data = try? Data(contentsOf: file, options: .mappedIfSafe), data.count <= Handed.most else { return [] }
    if let pass = try? PKPass(data: data) { return [pass] }
    return Zip.files(in: data) { $0.lowercased().hasSuffix(".pkpass") }.compactMap { try? PKPass(data: $0) }
  }
}

nonisolated enum Zip {
  static func files(in data: Data, most: Int = 50_000_000, count: Int = 16, wanted: (String) -> Bool) -> [Data] {
    let bytes = [UInt8](data)
    func number(_ at: Int, _ width: Int) -> Int? {
      guard at >= 0, at + width <= bytes.count else { return nil }
      return (0..<width).reduce(0) { $0 | Int(bytes[at + $1]) << (8 * $1) }
    }
    guard bytes.count >= 22,
      let end = stride(from: bytes.count - 22, through: max(0, bytes.count - 22 - 0xFFFF), by: -1).first(where: { number($0, 4) == 0x0605_4B50 }),
      let entries = number(end + 10, 2), var at = number(end + 16, 4)
    else { return [] }
    var files: [Data] = []
    for _ in 0..<entries where files.count < count {
      guard number(at, 4) == 0x0201_4B50, let method = number(at + 10, 2), let packed = number(at + 20, 4), let size = number(at + 24, 4),
        let nameLength = number(at + 28, 2), let extra = number(at + 30, 2), let comment = number(at + 32, 2), let header = number(at + 42, 4),
        at + 46 + nameLength <= bytes.count
      else { break }
      let name = String(decoding: bytes[(at + 46)..<(at + 46 + nameLength)], as: UTF8.self)
      at += 46 + nameLength + extra + comment
      guard wanted(name), size <= most, number(header, 4) == 0x0403_4B50, let headerName = number(header + 26, 2),
        let headerExtra = number(header + 28, 2)
      else { continue }
      let start = header + 30 + headerName + headerExtra
      guard start + packed <= bytes.count else { continue }
      switch method {
      case 0 where packed == size:
        files.append(Data(bytes[start..<(start + packed)]))
      case 8:
        var whole = [UInt8](repeating: 0, count: size + 1)
        let got = bytes[start..<(start + packed)].withUnsafeBufferPointer { source in
          source.baseAddress.map { compression_decode_buffer(&whole, size + 1, $0, packed, nil, COMPRESSION_ZLIB) } ?? 0
        }
        if got == size { files.append(Data(whole[..<size])) }
      default:
        continue
      }
    }
    return files
  }
}
