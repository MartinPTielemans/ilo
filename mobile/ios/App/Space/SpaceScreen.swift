import IloSync
import SwiftUI

struct SpaceScreen: View {
  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @State private var query = ""
  @State private var site: SiteSearch?
  @State private var band: CGFloat = 0
  @State private var page = CGSize.zero
  @State private var turn = SpaceTurn()
  @FocusState private var focused: Bool
  @Environment(\.low) private var low

  var body: some View {
    let account = browser.account
    let typing = !query.isEmpty || site != nil
    let bare = typing || (low && focused)
    let lie = low ? AnyLayout(HStackLayout(spacing: 0)) : AnyLayout(VStackLayout(spacing: 0))
    VStack(spacing: 0) {
      if account.spaces.isEmpty {
        NoSpaces()
      } else if query.trimmingCharacters(in: .whitespaces).isEmpty, site == nil {
        SpacePager(turn: turn) { focused = false }
      } else {
        if let space = browser.currentSpace { SpaceTitle(space: space) }
        SearchResults(query: query, site: site, pick: open, go: go)
      }

      if let problem = account.problem {
        Text(problem)
          .scaled(13, relativeTo: .footnote)
          .foregroundStyle(palette.soft)
          .frame(maxWidth: .infinity, alignment: .leading)
          .padding(.horizontal, Column.side + Column.inset)
          .padding(.top, 8)
          .transition(.opacity)
      }
    }
    .safeAreaInset(edge: .bottom, spacing: 0) {
      VStack(spacing: 0) {
        if !(low && focused) { SpaceDots() }

        if !bare { ArchiveNote { focused = false } }

        VStack(spacing: 0) {
          if !bare { SyncOffer() }
          lie {
            if !bare { PinTiles(turn: turn) }
            SearchBar(
              query: $query, site: $site, focused: $focused, open: focused, fieldOff: account.spaces.isEmpty, docked: true,
              menu: { browser.sheet = browser.downloads.news ? .downloads : .settings }, submit: submit
            )
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { browser.places.bar = $0 }
          }
        }
        .padding(Dock.inset)
        .contentShape(.rect)
        .gesture(
          Sideways(isOn: !typing) { distance in
            turn.moved(distance, on: browser.currentSpace?.id, among: account.spaces.map(\.id))
          } ended: { distance, speed in
            let landing = turn.landing(distance, speed: speed, on: browser.currentSpace?.id, among: account.spaces.map(\.id))
            withAnimation(Motion.sheet) {
              turn.rest()
              browser.space = landing
            }
          }
        )
        .dockGlass()
        .padding(.horizontal, Dock.margin)
        .padding(.bottom, focused || band <= 0 ? Dock.margin : min(Dock.margin, Bar.smallFoot(band: band) - band))
        .animation(Motion.quick, value: bare)
      }
    }
    .background {
      GeometryReader { area in
        let insets = area.safeAreaInsets
        Color.clear
          .onChange(of: insets.bottom, initial: true) { band = insets.bottom }
          .onChange(
            of: CGSize(width: area.size.width + insets.leading + insets.trailing, height: area.size.height + insets.bottom),
            initial: true
          ) { _, shape in page = shape }
      }
      .ignoresSafeArea(.keyboard)
    }
    .environment(\.pageShape, page)
    .overlay(alignment: .top) {
      GeometryReader { top in
        LinearGradient(
          stops: [.init(color: palette.groundTop, location: 0.45), .init(color: palette.groundTop.opacity(0), location: 1)],
          startPoint: .top, endPoint: .bottom
        )
        .frame(height: top.safeAreaInsets.top + Card.rowGap)
        .offset(y: -top.safeAreaInsets.top)
      }
      .allowsHitTesting(false)
      .accessibilityHidden(true)
    }
    .foregroundStyle(palette.text)
    .background { Ground() }
    .animation(Motion.quick, value: account.problem)
    .onAppear {
      if browser.wantsKeyboard {
        browser.wantsKeyboard = false
        focused = true
      }
    }
    .onChange(of: browser.shown) {
      if browser.shown != nil {
        focused = false
        query = ""
        site = nil
      }
    }
  }

  private func submit() {
    guard let destination = Destination(query, on: site, engine: browser.settings.searchEngine) else { return }
    go(destination)
  }

  private func go(_ destination: Destination) {
    browser.go(destination)
  }

  private func open(_ node: SyncedNode) {
    browser.open(node)
  }
}

struct SearchBar: View {
  @Binding var query: String
  @Binding var site: SiteSearch?
  var focused: FocusState<Bool>.Binding
  let open: Bool
  var selectsAll = false
  var fieldOff = false
  var docked = false
  var menu: (() -> Void)?
  let submit: () -> Void

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @State private var selection: TextSelection?
  @State private var name = ""
  @State private var nameWidth: CGFloat = 0

  private var text: Binding<String> {
    Binding {
      site == nil ? query : name + query
    } set: { new in
      if site != nil {
        if let typed = SiteSearch.query(in: new, after: name) {
          query = typed
        } else {
          site = nil
          query = SiteSearch.left(of: name, as: new)
        }
      } else if new.last?.isWhitespace == true, let entered = SiteSearch.entered(new, after: query, among: browser.siteSearches) {
        name = new
        site = entered
        query = ""
      } else {
        query = new
      }
    }
  }

  var body: some View {
    HStack(spacing: Dock.gap) {
      field(open: open)
        .fieldGlass(open: open, apart: !docked && !open && menu != nil, docked: docked) { if !fieldOff { focused.wrappedValue = true } }
      if docked, !open, let menu {
        let mark = browser.downloads.mark
        Button(action: menu) {
          MarkGlyph(mark: mark, ticking: browser.downloads.ticking, resting: "chevron.up")
            .font(.system(size: 15, weight: .semibold))
            .foregroundStyle(mark == .trouble ? palette.alarm : palette.glassText)
            .frame(width: Dock.field, height: Dock.field)
            .background(palette.dockFill, in: .circle)
            .overlay { MarkRing(mark: mark, size: Dock.field, waits: true).foregroundStyle(palette.glassText) }
            .contentShape(.circle)
        }
        .buttonStyle(PressStyle())
        .accessibilityLabel(browser.downloads.news ? "Downloads" : "Settings")
        .accessibilityValue(mark.spoken)
        .transition(.opacity)
      }
    }
    .dynamicTypeSize(...DynamicTypeSize.accessibility1)
    .animation(Motion.quick, value: open)
    .animation(Motion.settle, value: site)
    .onChange(of: open) {
      if open, selectsAll, !query.isEmpty {
        selection = TextSelection(range: query.startIndex..<query.endIndex)
      }
      if !open, query.isEmpty { site = nil }
    }
  }

  private func field(open: Bool) -> some View {
    HStack(spacing: open ? Column.gap : 10) {
      Image(systemName: "magnifyingglass")
        .font(.system(size: 17, weight: .medium))
        .foregroundStyle(palette.glassSoft)
        .frame(width: open ? Column.icon : 34)
        .accessibilityHidden(true)

      if let site {
        SiteSearchChip(site: site)
          .padding(.trailing, -4)
          .transition(.scale(scale: 0.8, anchor: .leading).combined(with: .opacity))
          .background {
            Text(name.replacingOccurrences(of: " ", with: "\u{00A0}"))
              .scaled(open ? 18 : 17)
              .lineLimit(1)
              .fixedSize()
              .hidden()
              .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { nameWidth = $0 }
          }
      }

      TextField("", text: text, selection: $selection, prompt: Text("Search or enter address").foregroundStyle(palette.glassSoft))
        .focused(focused)
        .scaled(open ? 18 : 17)
        .foregroundStyle(palette.glassText)
        .tint(palette.accent)
        .keyboardType(.webSearch)
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .submitLabel(.go)
        .onSubmit(submit)
        .accessibilityLabel(site.map { "Search \($0.name)" } ?? "Search or enter address")
        .accessibilityValue(query)
        .disabled(fieldOff)
        .padding(.leading, site == nil ? 0 : -nameWidth)
        .clipped()
        .overlay(alignment: .leading) {
          if let site, query.isEmpty {
            Text("Search \(site.name)")
              .scaled(open ? 18 : 17)
              .foregroundStyle(palette.glassSoft)
              .lineLimit(1)
              .allowsHitTesting(false)
              .accessibilityHidden(true)
          }
        }

      if open {
        if !query.isEmpty || site != nil {
          Button {
            if query.isEmpty { site = nil }
            query = ""
            selection = nil
          } label: {
            Image(systemName: "xmark.circle.fill")
              .font(.system(size: 18))
              .foregroundStyle(palette.glassSoft)
              .frame(width: 44, height: 44)
              .contentShape(.rect)
          }
          .padding(.trailing, -12)
          .accessibilityLabel("Clear")
        }
      } else if !docked, let menu {
        RoundButton(symbol: "chevron.up", label: "Settings", apart: true, action: menu)
      }
    }
  }
}

private struct SpaceDots: View {
  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    let spaces = browser.account.spaces
    let current = browser.currentSpace
    HStack(spacing: 8) {
      ForEach(spaces) { space in
        Circle()
          .fill(space.id == current?.id ? palette.accent : palette.faint)
          .frame(width: 6, height: 6)
      }
    }
    .opacity(spaces.count > 1 ? 1 : 0)
    .padding(.top, 16)
    .padding(.bottom, 10)
    .animation(Motion.quick, value: current?.id)
    .accessibilityElement()
    .accessibilityLabel(current.map { "Space \($0.name)" } ?? "")
    .accessibilityValue(spaces.count > 1 ? "\((spaces.firstIndex { $0.id == current?.id } ?? 0) + 1) of \(spaces.count)" : "")
    .accessibilityHidden(spaces.count < 2)
  }
}

private struct NoSpaces: View {
  @Environment(\.palette) private var palette

  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      Text("ilo")
        .scaled(34, .bold, relativeTo: .largeTitle)
        .padding(.top, 6)
      Spacer()
      Text("No Spaces yet")
        .scaled(20, .semibold, relativeTo: .title3)
      Text("Make one in ilo on your computer and it shows up here.")
        .scaled(16, relativeTo: .callout)
        .foregroundStyle(palette.soft)
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(.horizontal, Column.side + Column.inset)
  }
}
