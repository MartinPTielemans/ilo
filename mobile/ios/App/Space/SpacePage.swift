import IloSync
import SwiftUI

extension SyncedSpace {
  var title: String {
    icon.isEmpty ? name : "\(icon) \(name)"
  }
}

extension IloAccount {
  func allPinned(in space: String, folder: String? = nil) -> [SyncedNode] {
    pinned(in: space, folder: folder).flatMap { $0.kind == .folder ? allPinned(in: space, folder: $0.id) : [$0] }
  }
}

struct SpacePager: View {
  let turn: SpaceTurn
  let rest: () -> Void

  @Environment(Browser.self) private var browser

  var body: some View {
    @Bindable var browser = browser
    ScrollViewReader { pages in
      ScrollView(.horizontal) {
        HStack(spacing: 0) {
          ForEach(browser.account.spaces) { space in
            SpacePage(space: space)
              .containerRelativeFrame(.horizontal)
          }
        }
        .scrollTargetLayout()
        .modifier(Drawn(turn: turn))
      }
      .scrollTargetBehavior(.paging)
      .scrollPosition(id: $browser.space)
      .scrollIndicators(.hidden)
      .clipShape(Rectangle().scale(x: 1, y: 3))
      .contentShape(.rect)
      .onTapGesture(perform: rest)
      .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { turn.width = $0 }
      .onAppear {
        if browser.space == nil { browser.space = browser.account.spaces.first?.id }
        if let space = browser.space { pages.scrollTo(space, anchor: .leading) }
      }
    }
  }

  private struct Drawn: ViewModifier {
    let turn: SpaceTurn

    func body(content: Content) -> some View {
      content.offset(x: turn.pull)
    }
  }
}

private struct SpacePage: View {
  let space: SyncedSpace

  private static let pages = "pages"

  @Environment(Browser.self) private var browser
  @State private var standing = true

  var body: some View {
    let account = browser.account
    let today = browser.today(in: space.id)
    let privates = browser.privateTabs(in: space.id)
    GeometryReader { room in
      ScrollViewReader { scroll in
        ScrollView(.vertical) {
          VStack(alignment: .leading, spacing: 0) {
            SpaceTitle(space: space)
            if !today.isEmpty || !privates.isEmpty {
              PageGrid(today: today, privates: privates, width: room.size.width)
            } else if account.pinned(in: space.id, folder: nil).isEmpty {
              EmptySpace(ofPhone: space.id == PhoneAccount.space.id)
            }
          }
          .frame(maxWidth: .infinity, minHeight: room.size.height, alignment: .bottomLeading)
          .id(Self.pages)
        }
        .defaultScrollAnchor(.bottom)
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.hidden)
        .onScrollGeometryChange(for: CGFloat.self) { $0.contentInsets.bottom } action: { before, now in
          if now > before {
            withAnimation(Motion.keyboard) { scroll.scrollTo(Self.pages, anchor: .bottom) }
          }
        }
        .onChange(of: browser.last, initial: true) {
          if let last = browser.last, today.contains(where: { $0.id == last }) || privates.contains(where: { $0.id == last }) {
            scroll.scrollTo(last)
          }
        }
        .onScrollPhaseChange { before, phase, context in
          if phase == .interacting {
            standing = false
          } else if phase == .idle, before == .interacting || before == .decelerating {
            let grid = context.geometry
            standing = grid.contentOffset.y >= grid.contentSize.height + grid.contentInsets.bottom - grid.containerSize.height - 1
          }
        }
        .onScrollGeometryChange(for: CGSize.self) { CGSize(width: $0.containerSize.width, height: $0.contentSize.height) } action: { _, _ in
          guard standing else { return }
          scroll.scrollTo(Self.pages, anchor: .bottom)
        }
      }
    }
  }
}

struct SpaceTitle: View {
  let space: SyncedSpace

  var body: some View {
    Text(space.title)
      .scaled(30, .bold, relativeTo: .largeTitle)
      .tracking(-0.4)
      .lineLimit(1)
      .minimumScaleFactor(0.6)
      .padding(.top, 12)
      .padding(.bottom, 14)
      .padding(.horizontal, Card.side + 4)
      .frame(maxWidth: .infinity, alignment: .leading)
      .accessibilityAddTraits(.isHeader)
  }
}

private struct EmptySpace: View {
  let ofPhone: Bool

  @Environment(\.palette) private var palette

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text("Nothing open here")
        .scaled(20, .semibold, relativeTo: .title3)
      Text(ofPhone ? "Search below to open a tab." : "Search below, or open a tab in this Space on your computer and it shows up here.")
        .scaled(16, relativeTo: .callout)
        .foregroundStyle(palette.soft)
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(.horizontal, Card.side + 4)
    .padding(.bottom, 8)
  }
}

private struct PageGrid: View {
  let today: [SyncedNode]
  let privates: [WebTab]
  let width: CGFloat

  @Environment(Browser.self) private var browser
  @Environment(\.pageShape) private var page

  var body: some View {
    let last = browser.last
    let tall = Card.picture(width: Card.width(in: width), page: page)
    LazyVGrid(
      columns: Array(repeating: GridItem(.flexible(), spacing: Card.columnGap), count: Card.across(in: width)), spacing: Card.rowGap
    ) {
      ForEach(today) { node in
        PageCard(node: node, current: node.id == last, tall: tall)
      }
      ForEach(privates) { tab in
        PrivateCard(tab: tab, current: tab.id == last, tall: tall)
          .id(tab.id)
      }
    }
    .padding(.horizontal, Card.side)
  }
}

private struct PageCard: View {
  let node: SyncedNode
  let current: Bool
  let tall: CGFloat

  @Environment(Browser.self) private var browser
  @Environment(TabCache.self) private var cache
  @Environment(\.palette) private var palette

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Button {
        browser.open(node)
      } label: {
        picture
          .clipShape(.rect(cornerRadius: Card.radius, style: .continuous))
          .background {
            RoundedRectangle(cornerRadius: Card.radius, style: .continuous)
              .fill(palette.overlay)
              .shadow(color: palette.cardShadow, radius: 11, y: 8)
          }
          .overlay {
            if current {
              RoundedRectangle(cornerRadius: Card.radius + Card.ring, style: .continuous)
                .strokeBorder(palette.accent, lineWidth: Card.ring)
                .padding(-Card.ring)
            } else {
              RoundedRectangle(cornerRadius: Card.radius, style: .continuous).strokeBorder(palette.rim)
            }
          }
      }
      .buttonStyle(PressStyle())
      .accessibilityLabel(node.label)
      .accessibilityValue(current ? "Last open" : "")
      .accessibilityHint("Opens the page")
      .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { browser.places.frames[node.id] = $0 }
      .overlay(alignment: .topTrailing) { CardClose(label: node.label, action: close) }

      HStack(spacing: 7) {
        SiteIcon(url: node.url, label: node.label, emoji: node.icon, size: 16)
        Text(node.label)
          .scaled(13, .medium, relativeTo: .footnote)
          .lineLimit(1)
      }
      .padding(.horizontal, 4)
      .padding(.top, 8)
      .accessibilityHidden(true)
    }
    .contentShape(.contextMenuPreview, .rect(cornerRadius: Card.radius, style: .continuous))
    .contextMenu {
      Button("Close Tab", systemImage: "xmark", role: .destructive, action: close)
      if let url = node.url {
        Button("Copy Link", systemImage: "link") { browser.copyLink(url) }
      }
      MoveMenu(id: node.id)
    }
    .accessibilityElement(children: .contain)
    .task { await cache.load(node.id) }
  }

  private var picture: some View {
    Color.clear
      .frame(height: tall)
      .frame(maxWidth: .infinity)
      .overlay(alignment: .top) {
        if let state = browser.state(of: node.id) {
          StateCard(state: state)
        } else if let picture = cache.picture(of: node.id) {
          Image(uiImage: picture)
            .resizable()
            .aspectRatio(contentMode: .fill)
        } else {
          ZStack {
            palette.overlay
            palette.accent.opacity(0.22)
            SiteIcon(url: node.url, label: node.label, emoji: node.icon, size: 44)
          }
        }
      }
  }

  private func close() {
    withAnimation(Motion.settle) { browser.close(node.id) }
  }
}

struct CardClose: View {
  let label: String
  let action: () -> Void

  var body: some View {
    Button(action: action) {
      Image(systemName: "xmark")
        .font(.system(size: 11, weight: .bold))
        .foregroundStyle(.white)
        .frame(width: Card.close, height: Card.close)
        .background(Palette.closePlate, in: .circle)
        .frame(width: Card.touch, height: Card.touch)
        .contentShape(.rect)
    }
    .buttonStyle(PressStyle())
    .padding(Card.closeInset - (Card.touch - Card.close) / 2)
    .accessibilityLabel("Close \(label)")
  }
}

struct PinTiles: View {
  let turn: SpaceTurn

  @Environment(Browser.self) private var browser
  @Environment(\.low) private var low

  var body: some View {
    if let space = browser.currentSpace {
      let tiles = browser.dockTiles(in: space.id, low: low)
      let rows = Dock.rows(for: tiles.count)
      let live = [space.id] + [turn.toward].compactMap { $0 }.filter { $0 != space.id }
      Lead {
        ForEach(live, id: \.self) { id in
          let incoming = id != space.id
          grid(incoming ? browser.dockTiles(in: id, low: low) : tiles, in: id)
            .modifier(Fading(turn: turn, incoming: incoming))
            .allowsHitTesting(!incoming)
            .accessibilityHidden(incoming)
            .transition(.opacity)
        }
      }
      .clipped()
      .frame(width: low ? Dock.pitch * CGFloat(min(tiles.count, Dock.across)) : nil)
      .padding(.top, rows == .none || low ? 0 : Dock.top - Dock.inset)
      .padding(.bottom, rows == .none || low ? 0 : Dock.pinsFoot)
      .padding(.trailing, rows == .none || !low ? 0 : Dock.gap)
      .dynamicTypeSize(...DynamicTypeSize.xLarge)
      .animation(Motion.sheet, value: space.id)
      .animation(Motion.sheet, value: tiles)
    }
  }

  private func grid(_ tiles: DockTiles, in space: String) -> some View {
    let across = low ? max(1, min(tiles.count, Dock.across)) : Dock.across
    return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 0), count: across), spacing: Dock.rowGap) {
      ForEach(tiles.shown) { slot in
        switch slot {
        case .favourite(let favourite): FavouriteTile(favourite: favourite, space: space).transition(.opacity)
        case .pin(let node): PinTile(node: node).transition(.opacity)
        }
      }
      if !tiles.more.isEmpty { MoreTile().transition(.opacity) }
    }
  }

  private struct Fading: ViewModifier {
    let turn: SpaceTurn
    let incoming: Bool

    func body(content: Content) -> some View {
      content.opacity(incoming ? turn.progress : 1 - turn.progress)
    }
  }

  private struct Lead: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
      subviews.first?.sizeThatFits(proposal) ?? .zero
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
      for view in subviews {
        view.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: nil))
      }
    }
  }
}

extension Browser {
  func dockTiles(in space: String, low: Bool = false) -> DockTiles {
    DockTiles(
      favourites: settings.favourites, pinned: account.pinned(in: space, folder: nil), hidden: settings.hiddenTiles,
      room: Dock.across * (low ? 1 : 2))
  }

  func hideTile(_ id: String) {
    withAnimation(Motion.quick) { settings.hideTile(id, knownBy: account.node(id).map(DockTiles.mark)) }
  }
}

private struct HideButton: View {
  let id: String

  @Environment(Browser.self) private var browser

  var body: some View {
    Button("Hide on This Phone", systemImage: "eye.slash") { browser.hideTile(id) }
  }
}

private struct MoveMenu: View {
  let id: String

  @Environment(Browser.self) private var browser

  var body: some View {
    let spaces = browser.spacesToMove(id)
    if !spaces.isEmpty {
      Menu("Move to Space", systemImage: MoveTargets.symbol) { MoveTargets(id: id, spaces: spaces) }
    }
  }
}

struct MoveTargets: View {
  let id: String
  let spaces: [SyncedSpace]
  var done: () -> Void = {}

  @Environment(Browser.self) private var browser
  @Environment(\.colorScheme) private var scheme

  static let symbol = "arrow.up.forward.square"

  var body: some View {
    ForEach(spaces) { space in
      Button {
        withAnimation(Motion.settle) { browser.move(id, to: space.id) }
        done()
      } label: {
        Label {
          Text(space.title)
        } icon: {
          if let dot = UIImage(systemName: "circle.fill")?
            .withTintColor(UIColor(Palette(scheme, space: space).accent), renderingMode: .alwaysOriginal)
          {
            Image(uiImage: dot)
          }
        }
      }
    }
  }
}

private struct MoreTile: View {
  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    Button {
      browser.sheet = .more
    } label: {
      Tile(label: "More") {
        Image(systemName: "ellipsis")
          .font(.system(size: Dock.moreIcon, weight: .semibold))
          .foregroundStyle(palette.glassSoft)
      }
    }
    .buttonStyle(PressStyle())
    .accessibilityLabel("More")
    .accessibilityHint("The rest of the pinned tabs")
  }
}

private struct Tile<Icon: View>: View {
  let label: String
  @ViewBuilder var icon: Icon

  @Environment(\.palette) private var palette

  var body: some View {
    VStack(spacing: 5) {
      icon
        .frame(width: Dock.tile, height: Dock.tile)
        .background(palette.dockFill, in: .rect(cornerRadius: Dock.tileRadius, style: .continuous))
      Text(label)
        .scaled(11, relativeTo: .caption2)
        .foregroundStyle(palette.glassSoft)
        .lineLimit(1)
        .frame(maxWidth: Dock.tileLabel)
    }
    .frame(maxWidth: .infinity)
    .contentShape(.rect)
  }
}

private struct FavouriteTile: View {
  let favourite: Favourite
  let space: String

  @Environment(Browser.self) private var browser

  var body: some View {
    let name = favourite.title.isEmpty ? Site.name(of: favourite.url) : favourite.title
    Button {
      if let open = browser.today(in: space).first(where: { $0.url == favourite.url }) {
        browser.open(open)
      } else {
        browser.openNew(favourite.url, title: favourite.title)
      }
    } label: {
      Tile(label: name) {
        SiteIcon(url: favourite.url, label: favourite.title, size: Dock.tileIcon)
      }
    }
    .buttonStyle(PressStyle())
    .accessibilityLabel(name)
    .contextMenu {
      Button("Remove from Favourites", systemImage: "star.slash", role: .destructive) {
        browser.settings.removeFavourite(favourite.url)
      }
      HideButton(id: DockSlot.id(of: favourite.url))
    }
  }
}

private struct PinTile: View {
  let node: SyncedNode

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    if node.kind == .folder {
      Button {
        browser.sheet = .folder(node.id)
      } label: {
        Tile(label: node.label) {
          Image(systemName: "folder.fill")
            .font(.system(size: 24, weight: .medium))
            .foregroundStyle(palette.glassSoft)
        }
      }
      .buttonStyle(PressStyle())
      .accessibilityLabel(node.label)
      .accessibilityHint("Folder")
      .contextMenu { HideButton(id: node.id) }
    } else {
      Button {
        browser.open(node)
      } label: {
        Tile(label: node.label) {
          SiteIcon(url: node.url, label: node.label, emoji: node.icon, size: Dock.tileIcon)
        }
      }
      .buttonStyle(PressStyle())
      .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { browser.places.frames[node.id] = $0 }
      .accessibilityLabel(node.label)
      .contextMenu {
        Button("Unpin", systemImage: "pin.slash") { browser.account.unpin(node.id) }
        if let url = node.url {
          Button("Copy Link", systemImage: "link") { browser.copyLink(url) }
        }
        MoveMenu(id: node.id)
        HideButton(id: node.id)
      }
    }
  }
}

struct MoreSheet: View {
  @Environment(Browser.self) private var browser
  @Environment(\.low) private var low

  var body: some View {
    let space = browser.currentSpace?.id ?? ""
    let more = browser.dockTiles(in: space, low: low).more
    VStack(alignment: .leading, spacing: 0) {
      Text("More")
        .scaled(20, .semibold, relativeTo: .title3)
        .padding(.horizontal, Column.inset)
        .padding(.vertical, 8)
        .accessibilityAddTraits(.isHeader)
      SheetRows(from: .top, most: Dock.listHeight) { rows(more, in: space) }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .onChange(of: more.isEmpty) { if more.isEmpty, browser.sheet == .more { browser.sheet = nil } }
  }

  private func rows(_ more: [DockSlot], in space: String) -> some View {
    VStack(spacing: 0) {
      ForEach(more) { slot in
        switch slot {
        case .favourite(let favourite): FavouriteRow(favourite: favourite, space: space)
        case .pin(let node):
          if node.kind == .folder {
            FolderRow(node: node, depth: 0, hides: true)
          } else {
            PinnedRow(node: node, depth: 0, hides: true)
          }
        }
      }
    }
  }
}

private struct FavouriteRow: View {
  let favourite: Favourite
  let space: String

  @Environment(Browser.self) private var browser

  var body: some View {
    Button {
      browser.sheet = nil
      if let open = browser.today(in: space).first(where: { $0.url == favourite.url }) {
        browser.open(open)
      } else {
        browser.openNew(favourite.url, title: favourite.title)
      }
    } label: {
      RowLabel(title: DockSlot.favourite(favourite).label) {
        SiteIcon(url: favourite.url, label: favourite.title)
      }
    }
    .buttonStyle(RowStyle())
    .contextMenu {
      Button("Remove from Favourites", systemImage: "star.slash", role: .destructive) {
        browser.settings.removeFavourite(favourite.url)
      }
      HideButton(id: DockSlot.id(of: favourite.url))
    }
  }
}

struct FolderSheet: View {
  let folder: String

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    if let node = browser.account.node(folder) {
      VStack(alignment: .leading, spacing: 0) {
        Text(node.label)
          .scaled(20, .semibold, relativeTo: .title3)
          .lineLimit(1)
          .padding(.horizontal, Column.inset)
          .padding(.vertical, 8)
          .accessibilityAddTraits(.isHeader)
        if browser.account.pinned(in: node.space, folder: node.id).isEmpty {
          Text("Nothing in this folder")
            .scaled(16, relativeTo: .callout)
            .foregroundStyle(palette.soft)
            .padding(.horizontal, Column.inset)
            .padding(.vertical, 12)
        } else {
          SheetRows(from: .top, most: Dock.listHeight) { rows(of: node) }
        }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
    }
  }

  private func rows(of node: SyncedNode) -> some View {
    VStack(spacing: 0) {
      PinnedRows(space: node.space, folder: node.id)
    }
  }
}

private struct PinnedRows: View {
  let space: String
  let folder: String?
  var depth = 0

  @Environment(Browser.self) private var browser

  var body: some View {
    ForEach(browser.account.pinned(in: space, folder: folder)) { node in
      if node.kind == .folder {
        FolderRow(node: node, depth: depth)
      } else {
        PinnedRow(node: node, depth: depth)
      }
    }
  }
}

private struct PinnedRow: View {
  let node: SyncedNode
  let depth: Int
  var hides = false

  @Environment(Browser.self) private var browser

  var body: some View {
    Button {
      browser.open(node)
    } label: {
      RowLabel(depth: depth, title: node.label) {
        SiteIcon(url: node.url, label: node.label, emoji: node.icon)
      }
    }
    .buttonStyle(RowStyle())
    .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { browser.places.frames[node.id] = $0 }
    .onDisappear { browser.places.frames[node.id] = nil }
    .contextMenu {
      Button("Unpin", systemImage: "pin.slash") { browser.account.unpin(node.id) }
      if let url = node.url {
        Button("Copy Link", systemImage: "link") { browser.copyLink(url) }
      }
      MoveMenu(id: node.id)
      if hides { HideButton(id: node.id) }
    }
  }
}

private struct FolderRow: View {
  let node: SyncedNode
  let depth: Int
  var hides = false

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    let isOpen = browser.openFolders.contains(node.id)
    VStack(spacing: 0) {
      Button {
        withAnimation(Motion.quick) {
          if isOpen { browser.openFolders.remove(node.id) } else { browser.openFolders.insert(node.id) }
        }
      } label: {
        RowLabel(depth: depth, title: node.label) {
          Image(systemName: isOpen ? "folder.fill" : "folder")
            .font(.system(size: 16, weight: .medium))
            .foregroundStyle(palette.soft)
            .frame(width: Column.icon, height: Column.icon)
        }
      }
      .buttonStyle(RowStyle())
      .accessibilityValue(isOpen ? "Open" : "Closed")
      .accessibilityHint("Folder")
      .contextMenu { if hides { HideButton(id: node.id) } }

      if isOpen {
        PinnedRows(space: node.space, folder: node.id, depth: depth + 1)
          .transition(.opacity)
      }
    }
  }
}

struct RowLabel<Icon: View>: View {
  var depth = 0
  let title: String
  var detail = ""
  @ViewBuilder var icon: Icon

  @Environment(\.palette) private var palette

  var body: some View {
    HStack(spacing: Column.gap) {
      icon
      Text(title)
        .scaled(16, relativeTo: .callout)
        .lineLimit(1)
      if !detail.isEmpty {
        Text(detail)
          .scaled(14, relativeTo: .footnote)
          .foregroundStyle(palette.soft)
          .lineLimit(1)
          .layoutPriority(-1)
      }
      Spacer(minLength: 0)
    }
    .padding(.leading, Column.inset + CGFloat(depth) * 20)
    .padding(.trailing, Column.inset)
    .frame(minHeight: 48)
  }
}
