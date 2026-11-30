import IloSync
import SwiftUI

struct SearchResults: View {
  let query: String
  var site: SiteSearch?
  let pick: (SyncedNode) -> Void
  let go: (Destination) -> Void

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @State private var past: [Visit] = []

  private struct Asked: Equatable {
    var query: String
    var space: String?
    var onSite: Bool
  }

  var body: some View {
    let matches = site == nil ? browser.tabs(matching: query) : []
    let destination = Destination(query, on: site, engine: browser.settings.searchEngine)
    GeometryReader { room in
      ScrollView(.vertical) {
        VStack(spacing: 0) {
          if let site {
            ForEach(browser.searches(on: site, matching: query).reversed(), id: \.self) { past in
              Button {
                if let url = site.search(past) { go(.search(url)) }
              } label: {
                RowLabel(title: past, detail: "Search \(site.name)") {
                  Image(systemName: "clock.arrow.circlepath")
                    .font(.system(size: 16, weight: .medium))
                    .foregroundStyle(palette.soft)
                    .frame(width: Column.icon, height: Column.icon)
                }
                .frame(minHeight: 50)
              }
              .buttonStyle(RowStyle())
            }
          }
          ForEach(past.reversed()) { visit in
            Button {
              browser.revisit(visit)
            } label: {
              HistoryLabel(visit: visit, when: HistoryWords.day(visit.date, now: .now, calendar: .current))
            }
            .buttonStyle(RowStyle())
            .accessibilityHint("Opens the page from history")
          }
          ForEach(matches.reversed()) { node in
            Button {
              pick(node)
            } label: {
              RowLabel(title: node.label, detail: Site.name(of: node.url)) {
                SiteIcon(url: node.url, label: node.label, emoji: node.icon)
              }
              .frame(minHeight: 50)
            }
            .buttonStyle(RowStyle())
            .accessibilityHint("Switches to the tab")
          }
          if let destination {
            Button {
              go(destination)
            } label: {
              GoLabel(destination: destination, query: query, engine: site?.name ?? browser.settings.searchEngine.name)
            }
            .buttonStyle(PressStyle())
          }
        }
        .padding(.horizontal, Column.side)
        .padding(.bottom, 8)
        .frame(maxWidth: .infinity, minHeight: room.size.height, alignment: .bottom)
      }
      .defaultScrollAnchor(.bottom)
      .scrollBounceBehavior(.basedOnSize)
      .scrollIndicators(.hidden)
    }
    .task(id: Asked(query: query, space: browser.currentSpace?.id, onSite: site != nil)) {
      let found = site == nil ? await browser.pages(matching: query) : []
      if !Task.isCancelled { past = found }
    }
  }
}

private struct GoLabel: View {
  let destination: Destination
  let query: String
  let engine: String

  @Environment(\.palette) private var palette

  var body: some View {
    RowLabel(title: title, detail: detail) {
      Image(systemName: symbol)
        .font(.system(size: 16, weight: .medium))
        .foregroundStyle(palette.accent)
        .frame(width: Column.icon, height: Column.icon)
    }
    .frame(minHeight: 50)
    .background(palette.plate, in: .rect(cornerRadius: 12, style: .continuous))
  }

  private var title: String {
    switch destination {
    case .page(let url): Site.name(of: url) + (url.path().count > 1 ? url.path() : "")
    case .search: query.trimmingCharacters(in: .whitespaces)
    }
  }

  private var detail: String {
    switch destination {
    case .page: "Open"
    case .search: "Search \(engine)"
    }
  }

  private var symbol: String {
    switch destination {
    case .page: "globe"
    case .search: "magnifyingglass"
    }
  }
}
