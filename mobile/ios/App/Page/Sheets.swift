import IloSync
import SwiftUI

struct ActionSheet: View {
  let tab: WebTab

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @State private var copied = false

  var body: some View {
    let settings = browser.settings
    let isFavourite = settings.isFavourite(tab.url)
    let isPinned = tab.role != .today
    let isPrivate = tab.isPrivate
    VStack(spacing: 0) {
      SheetRows {
        if isPrivate {
          Text("Private: no history, cookies go when it closes, not synced. Files you download stay.")
            .scaled(13, relativeTo: .footnote)
            .foregroundStyle(palette.soft)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Column.inset)
            .padding(.top, 2)
            .padding(.bottom, 8)
        } else {
          SheetRow(symbol: "clock", title: "History") { browser.sheet = .history }
        }
        ReadingRows(tab: tab)
        if tab.isPDF {
          SheetRow(symbol: "folder", title: "Save to Files") {
            if let url = tab.url { browser.downloads.save(url, from: tab.webView, listed: !isPrivate) }
            browser.sheet = nil
          }
        } else {
          BlockingRow(tab: tab)
          if tab.exception != nil, tab.failure == nil {
            SheetRow(symbol: States.brokenLock, title: "Stop trusting this site") {
              tab.stopTrusting()
              browser.sheet = nil
            }
          }
          SheetRow(symbol: "desktopcomputer", title: tab.wantsDesktopSite ? "Request mobile site" : "Request desktop site") {
            tab.requestDesktopSite(!tab.wantsDesktopSite)
            browser.sheet = nil
          }
        }
        if tab.canPrint {
          SheetRow(symbol: "printer", title: "Print") {
            browser.sheet = nil
            browser.print(tab)
          }
        }
        if !isPrivate {
          SheetRow(symbol: isFavourite ? "star.fill" : "star", title: isFavourite ? "Remove from favourites" : "Add to favourites") {
            guard let url = tab.url else { return }
            if isFavourite {
              settings.removeFavourite(url)
            } else {
              settings.addFavourite(url, title: tab.title)
            }
          }
          MoveRow(tab: tab)
          SaveLoginRow(tab: tab)
        }
      }

      Rectangle()
        .fill(palette.text.opacity(0.12))
        .frame(height: 1)
        .padding(.horizontal, Column.inset)
        .padding(.top, 8)
        .padding(.bottom, 12)

      HStack(spacing: 8) {
        if isPrivate {
          Button(action: close) {
            BigLabel(symbol: "xmark", title: "Close")
          }
        } else {
          Button {
            browser.togglePin()
          } label: {
            BigLabel(symbol: isPinned ? "pin.slash" : "pin", title: isPinned ? "Unpin" : "Pin")
          }
        }
        Button {
          browser.sheet = nil
          tab.find()
        } label: {
          BigLabel(symbol: "magnifyingglass", title: "Find")
        }
        Button {
          if let url = tab.url { browser.copyLink(url, from: tab) }
          copied = true
        } label: {
          BigLabel(symbol: copied ? "checkmark" : "link", title: copied ? "Copied" : "Copy link")
        }
        .sensoryFeedback(.success, trigger: copied)
        if let url = tab.url {
          if tab.isPDF {
            Button {
              Task { browser.shared = await browser.copy(of: tab) ?? browser.link(url, from: tab) }
            } label: {
              BigLabel(symbol: "square.and.arrow.up", title: "Share")
            }
          } else {
            ShareLink(item: browser.link(url, from: tab)) {
              BigLabel(symbol: "square.and.arrow.up", title: "Share")
            }
          }
        }
      }
      .buttonStyle(PressStyle())
      .padding(.bottom, 8)

      Pill(tinted: true, floats: false) {
        RoundButton(symbol: "arrow.left", label: "Back", dimmed: !tab.canGoBack) { tab.webView.goBack() }
        RoundButton(symbol: "arrow.right", label: "Forward", dimmed: !tab.canGoForward) { tab.webView.goForward() }
        HostLabel(url: tab.url, isPrivate: isPrivate, distrusted: tab.distrusted)
          .frame(maxWidth: .infinity)
        Color.clear.frame(width: 34)
        RoundButton(symbol: tab.isLoading ? "xmark" : "arrow.clockwise", label: tab.isLoading ? "Stop" : "Reload") {
          if tab.isLoading {
            tab.webView.stopLoading()
          } else {
            tab.reload()
          }
        }
      }
      .privateChrome(isPrivate)
    }
  }

  private func close() {
    let id = tab.id
    withAnimation(reduceMotion ? Motion.quick : Motion.page) {
      browser.leave()
    } completion: {
      browser.left(id)
      withAnimation(Motion.settle) { browser.close(id) }
    }
  }
}

private struct SheetRow: View {
  let symbol: String
  let title: String
  let action: () -> Void

  @Environment(\.palette) private var palette

  var body: some View {
    Button(action: action) {
      RowLabel(title: title) {
        Image(systemName: symbol)
          .font(.system(size: 16, weight: .medium))
          .contentTransition(.symbolEffect(.replace))
          .foregroundStyle(palette.soft)
          .frame(width: Column.icon, height: Column.icon)
      }
    }
    .buttonStyle(RowStyle())
  }
}

private struct MoveRow: View {
  let tab: WebTab

  @Environment(Browser.self) private var browser

  var body: some View {
    let spaces = browser.spacesToMove(tab.id)
    if !spaces.isEmpty {
      Menu {
        MoveTargets(id: tab.id, spaces: spaces) { browser.sheet = nil }
      } label: {
        RowLabel(title: "Move to Space") {
          Image(systemName: MoveTargets.symbol).settingsIcon()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Move to Space")
      }
      .menuOrder(.fixed)
      .buttonStyle(RowStyle())
    }
  }
}

private struct BigLabel: View {
  let symbol: String
  let title: String

  @Environment(\.palette) private var palette

  var body: some View {
    VStack(spacing: 7) {
      Image(systemName: symbol)
        .font(.system(size: 18, weight: .medium))
        .contentTransition(.symbolEffect(.replace))
        .foregroundStyle(palette.text)
        .frame(height: 20)
      Text(title)
        .scaled(12, relativeTo: .caption)
        .foregroundStyle(palette.soft)
        .lineLimit(1)
        .minimumScaleFactor(0.8)
    }
    .frame(maxWidth: .infinity, minHeight: 72)
    .background(palette.plate, in: .rect(cornerRadius: 14, style: .continuous))
    .dynamicTypeSize(...DynamicTypeSize.xxLarge)
  }
}

struct SettingsSheet: View {
  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  private static let source = URL(string: "https://github.com/MartinPTielemans/ilo")!

  var body: some View {
    @Bindable var settings = browser.settings
    VStack(spacing: 0) {
      SheetRows {
        AccountRow()

        HStack(spacing: Column.gap) {
          RowLabel(title: "ilo \(version)", detail: "GPL-3.0") {
            Image(systemName: "info.circle")
              .settingsIcon()
          }
          Button("Source") {
            browser.sheet = nil
            browser.openNew(Self.source)
          }
          .buttonStyle(ChipStyle())
        }

        Rectangle()
          .fill(palette.text.opacity(0.12))
          .frame(height: 1)
          .padding(.horizontal, Column.inset)
          .padding(.vertical, 8)

        HiddenTiles()

        BlockingSetting()

        PasswordsSetting()

        SavePasswordsSetting()

        Menu {
          Picker("Search engine", selection: $settings.searchEngine) {
            ForEach(SearchEngine.all) { engine in
              Text(engine.name).tag(engine)
            }
          }
        } label: {
          HStack(spacing: Column.gap) {
            RowLabel(title: "Search engine") {
              Image(systemName: "magnifyingglass")
                .settingsIcon()
            }
            Text(settings.searchEngine.name)
              .scaled(16, relativeTo: .callout)
              .foregroundStyle(palette.soft)
            Image(systemName: "chevron.up.chevron.down")
              .font(.system(size: 12, weight: .semibold))
              .foregroundStyle(palette.soft)
              .padding(.trailing, Column.inset)
          }
          .contentShape(.rect)
        }
        .buttonStyle(RowStyle())

        ArchiveSetting()

        Toggle(isOn: $settings.keyboardOnLaunch) {
          RowLabel(title: "Open keyboard on launch") {
            Image(systemName: "keyboard")
              .settingsIcon()
          }
        }
        .tint(palette.accent)
        .padding(.trailing, Column.inset)

        Toggle(isOn: $settings.swipeAnywhere) {
          RowLabel(title: "Swipe anywhere to go back") {
            Image(systemName: "hand.draw")
              .settingsIcon()
          }
        }
        .tint(palette.accent)
        .padding(.trailing, Column.inset)
      }

      Rectangle()
        .fill(palette.text.opacity(0.12))
        .frame(height: 1)
        .padding(.horizontal, Column.inset)
        .padding(.top, 8)
        .padding(.bottom, 12)

      HStack(spacing: 8) {
        Button {
          browser.sheet = .history
        } label: {
          BigLabel(symbol: "clock", title: "History")
        }
        Button {
          browser.sheet = .archive
        } label: {
          BigLabel(symbol: "archivebox", title: "Archive")
        }
        Button {
          browser.sheet = .downloads
        } label: {
          BigLabel(symbol: "arrow.down.to.line", title: "Downloads")
        }
        Button {
          browser.openPrivate()
        } label: {
          BigLabel(symbol: PrivateMark.symbol, title: "Private tab")
        }
      }
      .buttonStyle(PressStyle())
    }
    .padding(.bottom, 4)
  }

  private var version: String {
    let info = Bundle.main.infoDictionary
    return "\(info?["CFBundleShortVersionString"] as? String ?? "") (\(info?["CFBundleVersion"] as? String ?? ""))"
  }
}

private struct HiddenTiles: View {
  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    let account = browser.account
    let hidden = browser.settings.hiddenTiles
    let all = browser.settings.favourites.map(DockSlot.favourite)
      + account.spaces.flatMap { account.pinned(in: $0.id, folder: nil) }.map(DockSlot.pin)
    let slots = all.filter { hidden.contains($0.id) }
    if !slots.isEmpty {
      VStack(alignment: .leading, spacing: 0) {
        Text("Hidden on This Phone")
          .scaled(13, .semibold, relativeTo: .footnote)
          .foregroundStyle(palette.soft)
          .padding(.horizontal, Column.inset)
          .padding(.top, 4)
          .padding(.bottom, 2)
          .accessibilityAddTraits(.isHeader)
        ViewThatFits(in: .vertical) {
          rows(slots)
          ScrollView(.vertical) { rows(slots) }
            .scrollIndicators(.hidden)
        }
        .frame(maxHeight: Dock.hiddenHeight)
        .fixedSize(horizontal: false, vertical: true)

        Rectangle()
          .fill(palette.text.opacity(0.12))
          .frame(height: 1)
          .padding(.horizontal, Column.inset)
          .padding(.vertical, 8)
      }
      .transition(.opacity)
    }
  }

  private func rows(_ slots: [DockSlot]) -> some View {
    VStack(spacing: 0) {
      ForEach(slots) { slot in
        HStack(spacing: Column.gap) {
          RowLabel(title: slot.label) {
            switch slot {
            case .favourite(let favourite):
              SiteIcon(url: favourite.url, label: favourite.title)
            case .pin(let node):
              if node.kind == .folder {
                Image(systemName: "folder.fill").settingsIcon()
              } else {
                SiteIcon(url: node.url, label: node.label, emoji: node.icon)
              }
            }
          }
          Button("Show") {
            withAnimation(Motion.quick) { browser.settings.showTile(slot.id) }
          }
          .buttonStyle(ChipStyle())
          .accessibilityLabel("Show \(slot.label)")
        }
      }
    }
  }
}

struct ChipStyle: ButtonStyle {
  var trailing = Column.inset

  @Environment(\.palette) private var palette

  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .scaled(14, .semibold, relativeTo: .footnote)
      .foregroundStyle(palette.text)
      .padding(.horizontal, 12)
      .frame(height: 34)
      .background(palette.button.opacity(configuration.isPressed ? 1.6 : 1), in: .rect(cornerRadius: 11, style: .continuous))
      .frame(minHeight: 48)
      .contentShape(.rect)
      .padding(.trailing, trailing)
  }
}

private struct SettingsIcon: ViewModifier {
  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    content
      .font(.system(size: 16, weight: .medium))
      .foregroundStyle(palette.soft)
      .frame(width: Column.icon, height: Column.icon)
  }
}

extension View {
  func settingsIcon() -> some View {
    modifier(SettingsIcon())
  }
}

struct PageSearch: View {
  let tab: WebTab

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @State private var query = ""
  @State private var site: SiteSearch?
  @State private var address = ""
  @FocusState private var focused: Bool

  var body: some View {
    let typed = site != nil || (query != address && !query.trimmingCharacters(in: .whitespaces).isEmpty)
    let inked = tab.isPrivate
    VStack(spacing: 0) {
      if typed {
        SearchResults(query: query, site: site, pick: { browser.open($0) }, go: { browser.go($0) })
      } else {
        Color.clear
          .contentShape(.rect)
          .onTapGesture { browser.searchingPage = false }
          .accessibilityLabel("Close")
          .accessibilityAddTraits(.isButton)
          .overlay(alignment: .bottom) {
            if inked, !tab.hasPage { PrivateWords(overField: true).padding(.bottom, PrivateMark.overField) }
          }
      }
      SearchBar(query: $query, site: $site, focused: $focused, open: focused, selectsAll: true) {
        if let destination = Destination(query, on: site, engine: browser.settings.searchEngine) { browser.go(destination) }
      }
    }
    .foregroundStyle(palette.text)
    .background {
      if typed || inked {
        Ground()
      } else {
        Color.black.opacity(0.4).ignoresSafeArea()
      }
    }
    .onAppear {
      address = tab.url?.absoluteString ?? ""
      query = address
      focused = true
    }
    .onChange(of: focused) {
      if !focused { browser.searchingPage = false }
    }
  }
}
