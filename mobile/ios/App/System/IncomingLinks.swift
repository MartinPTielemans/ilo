import SwiftUI

nonisolated enum IncomingLink {
  static func page(for url: URL?, blocker: BlockingChoice) -> URL? {
    guard let url, ["http", "https"].contains(url.scheme?.lowercased()), url.host() != nil else { return nil }
    return blocker.blocks(url) ? TrackingParameters.stripped(url) ?? url : url
  }
}

private struct ReceivesLinks: ViewModifier {
  @Environment(Browser.self) private var browser
  @State private var waiting: URL?

  func body(content: Content) -> some View {
    content
      .onOpenURL { receive($0) }
      .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { receive($0.webpageURL) }
      .onChange(of: browser.account.phase) { open() }
  }

  private func receive(_ url: URL?) {
    guard let page = IncomingLink.page(for: url, blocker: Blocker.shared.choice) else { return }
    waiting = page
    open()
  }

  private func open() {
    guard browser.account.phase == .ready, let page = waiting else { return }
    waiting = nil
    browser.openNew(page)
  }
}

extension View {
  func receivesLinks() -> some View {
    modifier(ReceivesLinks())
  }
}
