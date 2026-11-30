import CryptoKit
import Foundation
import Security

nonisolated struct CertificateException: Hashable, Sendable {
  let host: String
  let port: Int
  let fingerprint: Data

  init(host: String, port: Int, fingerprint: Data) {
    self.host = host.lowercased()
    self.port = port
    self.fingerprint = fingerprint
  }
}

nonisolated struct CertificateFacts: Equatable, Sendable {
  enum Fault: Equatable, Sendable {
    case ranOut(Date)
    case notValidUntil(Date)
    case wrongName
    case unknownSigner
    case other
  }

  struct Line: Equatable, Sendable {
    var label: String
    var value: String?
  }

  var madeOutTo: String
  var signedBy: String?
  var signedItself: Bool
  var faults: [Fault]

  var sentence: String {
    if faults.contains(.wrongName) { return "Its certificate is for another site." }
    for fault in faults {
      switch fault {
      case .ranOut: return "Its certificate ran out."
      case .notValidUntil: return "Its certificate isn't valid yet."
      default: continue
      }
    }
    if faults.contains(.unknownSigner) {
      return signedItself ? "It signed its own certificate, which anyone can do." : "Nobody the phone trusts signed its certificate."
    }
    return "The phone doesn't accept its certificate."
  }

  func lines(for host: String) -> [Line] {
    var lines = [Line(label: "Made out to", value: madeOutTo)]
    if signedItself {
      lines.append(Line(label: "Signed by", value: "itself"))
    } else if let signedBy {
      lines.append(Line(label: "Signed by", value: signedBy))
    }
    for fault in faults {
      switch fault {
      case .ranOut(let day): lines.append(Line(label: "Ran out on", value: Self.day(day)))
      case .notValidUntil(let day): lines.append(Line(label: "Not valid until", value: Self.day(day)))
      case .wrongName: lines.append(Line(label: "The name doesn't match", value: host))
      case .unknownSigner where !signedItself:
        lines.append(Line(label: signedBy == nil ? "Signed by nobody the phone trusts" : "Nobody the phone trusts signed that"))
      case .unknownSigner: break
      case .other: lines.append(Line(label: "The phone doesn't accept it"))
      }
    }
    return lines
  }

  static func day(_ date: Date) -> String {
    date.formatted(.dateTime.day().month(.wide).year())
  }
}

nonisolated struct CertificateFault: Equatable, Sendable {
  let exception: CertificateException
  let facts: CertificateFacts
}

final class CertificateExceptions {
  private var trusted: Set<CertificateException> = []
  private var marked: Set<CertificateException> = []

  func knows(host: String, port: Int) -> Bool {
    guard !marked.isEmpty else { return false }
    let host = host.lowercased()
    return marked.contains { $0.host == host && $0.port == port }
  }

  func trust(_ exception: CertificateException) {
    trusted.insert(exception)
    marked.insert(exception)
  }

  func stop(_ exception: CertificateException) {
    trusted.remove(exception)
  }

  func trusts(_ exception: CertificateException) -> Bool {
    trusted.contains(exception)
  }

  func marks(_ exception: CertificateException) -> Bool {
    marked.contains(exception)
  }
}

nonisolated struct ServerTrust: @unchecked Sendable {
  let trust: SecTrust

  init(_ trust: SecTrust) {
    self.trust = trust
  }
}

nonisolated enum Certificates {
  @concurrent static func exception(for server: ServerTrust, host: String, port: Int) async -> CertificateException? {
    leaf(of: server.trust).map { CertificateException(host: host, port: port, fingerprint: fingerprint(of: $0)) }
  }

  @concurrent static func fault(of server: ServerTrust, host: String, port: Int, now: Date = .now) async -> CertificateFault? {
    read(server.trust, host: host, port: port, now: now)
  }

  static func fingerprint(of certificate: SecCertificate) -> Data {
    Data(SHA256.hash(data: SecCertificateCopyData(certificate) as Data))
  }

  private static func leaf(of trust: SecTrust) -> SecCertificate? {
    SecTrustSetNetworkFetchAllowed(trust, false)
    return (SecTrustCopyCertificateChain(trust) as? [SecCertificate])?.first
  }

  static func read(_ trust: SecTrust, host: String, port: Int, now: Date) -> CertificateFault? {
    SecTrustSetNetworkFetchAllowed(trust, false)
    guard let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate], let leaf = chain.first else { return nil }
    let itself =
      SecCertificateCopyNormalizedIssuerSequence(leaf) as Data? == SecCertificateCopyNormalizedSubjectSequence(leaf) as Data?
    let signer = itself ? nil : chain.dropFirst().first.flatMap { SecCertificateCopySubjectSummary($0) as String? }

    var faults: [CertificateFacts.Fault] = []
    let from = SecCertificateCopyNotValidBeforeDate(leaf) as Date?
    let until = SecCertificateCopyNotValidAfterDate(leaf) as Date?
    if let until, now > until { faults.append(.ranOut(until)) }
    if let from, now < from { faults.append(.notValidUntil(from)) }
    var day = now
    if let from, let until, now < from || now > until {
      day = from.addingTimeInterval(until.timeIntervalSince(from) / 2)
    }
    if !passes(chain, for: host, anchors: chain, on: day), passes(chain, for: "", anchors: chain, on: day) { faults.append(.wrongName) }
    if !passes(chain, for: nil, anchors: nil, on: day) { faults.append(.unknownSigner) }
    if faults.isEmpty { faults.append(.other) }

    let facts = CertificateFacts(
      madeOutTo: SecCertificateCopySubjectSummary(leaf) as String? ?? host, signedBy: signer, signedItself: itself, faults: faults)
    return CertificateFault(exception: CertificateException(host: host, port: port, fingerprint: fingerprint(of: leaf)), facts: facts)
  }

  private static func passes(_ chain: [SecCertificate], for host: String?, anchors: [SecCertificate]?, on day: Date) -> Bool {
    let policy = host.map { SecPolicyCreateSSL(true, $0.isEmpty ? nil : $0 as CFString) } ?? SecPolicyCreateBasicX509()
    var made: SecTrust?
    guard SecTrustCreateWithCertificates(chain as CFArray, policy, &made) == errSecSuccess, let trust = made else { return false }
    SecTrustSetNetworkFetchAllowed(trust, false)
    SecTrustSetVerifyDate(trust, day as CFDate)
    if let anchors {
      SecTrustSetAnchorCertificates(trust, anchors as CFArray)
      SecTrustSetAnchorCertificatesOnly(trust, true)
    }
    return SecTrustEvaluateWithError(trust, nil)
  }
}
