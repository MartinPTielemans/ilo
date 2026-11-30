import Foundation
import Observation
import WebKit
import os

@Observable
final class Blocker {
  static let shared = Blocker()

  var isOn: Bool {
    get { choice.isOn }
    set { choice.isOn = newValue }
  }

  private(set) var choice: BlockingChoice {
    didSet {
      guard choice != oldValue else { return }
      defaults.set(choice.isOn, forKey: Key.isOn)
      defaults.set(choice.sitesOff.sorted(), forKey: Key.sitesOff)
      apply()
    }
  }

  @ObservationIgnored private let defaults: UserDefaults
  @ObservationIgnored private var lists: [WKContentRuleList] = []
  @ObservationIgnored private var views: [ObjectIdentifier: Attached] = [:]
  @ObservationIgnored private var started = false
  private var held: [ObjectIdentifier: [String: Bool]] = [:]

  private enum Key {
    static let isOn = "blocking"
    static let sitesOff = "blockingOffSites"
  }

  private struct Attached {
    weak var view: WKWebView?
    var watch: NSKeyValueObservation
    var count = 0
  }

  init(defaults: UserDefaults = .standard) {
    self.defaults = defaults
    choice = BlockingChoice(
      isOn: defaults.object(forKey: Key.isOn) as? Bool ?? true, sitesOff: Set(defaults.stringArray(forKey: Key.sitesOff) ?? []))
  }

  func blocks(_ url: URL?, in view: WKWebView? = nil) -> Bool {
    guard choice.isOn else { return false }
    if let view, let site = BlockingChoice.site(of: url), let own = held[ObjectIdentifier(view)]?[site] { return own }
    return choice.blocks(url)
  }

  func withoutTracking(_ url: URL, from page: URL? = nil, in view: WKWebView? = nil) -> URL? {
    blocks(url, in: view) ? TrackingParameters.stripped(url, followedFrom: page) : nil
  }

  func handedOn(_ url: URL, from page: URL? = nil, in view: WKWebView? = nil) -> URL {
    withoutTracking(url, from: page, in: view) ?? url
  }

  func set(_ blocks: Bool, at url: URL?) {
    choice.set(blocks, at: url)
  }

  func hold(_ blocks: Bool, at url: URL?, in view: WKWebView) {
    guard let site = BlockingChoice.site(of: url) else { return }
    let id = ObjectIdentifier(view)
    held[id, default: [:]][site] = blocks
    apply(to: id)
  }

  func attach(_ view: WKWebView) {
    start()
    views = views.filter { $0.value.view != nil }
    if !held.isEmpty { held = held.filter { views[$0.key] != nil } }
    let id = ObjectIdentifier(view)
    let watch = view.observe(\.url) { [weak self] view, _ in
      MainActor.assumeIsolated { self?.apply(to: id) }
    }
    views[id] = Attached(view: view, watch: watch)
    apply(to: id)
  }

  private func apply() {
    for id in views.keys { apply(to: id) }
  }

  private func apply(to id: ObjectIdentifier) {
    guard var attached = views[id], let view = attached.view else { return }
    let content = view.configuration.userContentController
    if blocks(view.url, in: view) {
      for list in lists.dropFirst(attached.count) { content.add(list) }
      attached.count = lists.count
    } else {
      for list in lists.prefix(attached.count) { content.remove(list) }
      attached.count = 0
    }
    views[id] = attached
  }

  private nonisolated struct Manifest: Decodable, Sendable {
    struct List: Decodable, Sendable {
      var file: String
      var rules: Int
    }
    var version: String
    var lists: [List]
  }

  private static let log = Logger(subsystem: Bundle.main.bundleIdentifier ?? "app.ilo.browser.ios", category: "blocking")

  func start() {
    guard !started else { return }
    started = true
    Task {
      guard let folder = Bundle.main.url(forResource: "Rules", withExtension: nil),
        let manifest = await Self.manifest(in: folder), let store = WKContentRuleListStore.default()
      else {
        Self.log.error("No rules in the app, so nothing is blocked.")
        return
      }
      let began = ContinuousClock.now
      var compiled = 0
      var current: Set<String> = []
      for (index, entry) in manifest.lists.enumerated() {
        let name = "ilo-\(manifest.version)-\(index)"
        current.insert(name)
        var list = try? await store.contentRuleList(forIdentifier: name)
        if list == nil, let rules = await Self.rules(at: folder.appending(path: entry.file)) {
          do {
            list = try await store.compileContentRuleList(forIdentifier: name, encodedContentRuleList: rules)
            compiled += 1
          } catch {
            Self.log.error("WebKit didn't take \(entry.file, privacy: .public): \(error.localizedDescription, privacy: .public)")
          }
        }
        if let list {
          lists.append(list)
          apply()
        }
      }
      let rules = manifest.lists.reduce(0) { $0 + $1.rules }
      Self.log.notice(
        "\(self.lists.count) lists of \(rules) rules ready in \(ContinuousClock.now - began, privacy: .public), \(compiled) compiled now.")
      for name in await store.availableIdentifiers() ?? [] where name.hasPrefix("ilo-") && !current.contains(name) {
        try? await store.removeContentRuleList(forIdentifier: name)
      }
    }
  }

  @concurrent private nonisolated static func manifest(in folder: URL) async -> Manifest? {
    guard let data = try? Data(contentsOf: folder.appending(path: "manifest.json")) else { return nil }
    return try? JSONDecoder().decode(Manifest.self, from: data)
  }

  @concurrent private nonisolated static func rules(at file: URL) async -> String? {
    guard let packed = try? Data(contentsOf: file), let data = try? (packed as NSData).decompressed(using: .lzfse) else { return nil }
    return String(data: data as Data, encoding: .utf8)
  }
}
