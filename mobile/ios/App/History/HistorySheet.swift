import SwiftUI

struct HistoryLabel: View {
  let url: URL
  let title: String
  let label: String
  let when: String

  init(visit: Visit, when: String) {
    self.init(url: visit.url, title: visit.title, label: visit.label, when: when)
  }

  init(url: URL, title: String, label: String, when: String) {
    self.url = url
    self.title = title
    self.label = label
    self.when = when
  }

  @Environment(\.palette) private var palette

  var body: some View {
    HStack(spacing: 0) {
      RowLabel(title: label, detail: Site.name(of: url)) {
        SiteIcon(url: url, label: title, asks: false)
      }
      Text(when)
        .scaled(13, relativeTo: .footnote)
        .monospacedDigit()
        .foregroundStyle(palette.soft)
        .lineLimit(1)
        .fixedSize()
        .padding(.trailing, Column.inset)
    }
    .frame(minHeight: Listed.row)
  }
}

struct HistorySheet: View {
  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @State private var list: HistoryList?
  @State private var swiped: Visit.ID?
  @State private var asksEverything = false

  init(history: History?) {
    _list = State(initialValue: history.map { HistoryList(history: $0) })
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Text("History")
        .scaled(20, .semibold, relativeTo: .title3)
        .padding(.horizontal, Column.inset)
        .padding(.vertical, 8)
        .accessibilityAddTraits(.isHeader)

      if let list, list.loaded, !list.nothingKept {
        DayRows(
          days: list.days.map { ListedDay(start: $0.start, rows: $0.pages) }, kept: (list.kept.pages, list.kept.days), changes: list.changes,
          nothing: "Nothing in history matches", swiped: $swiped, order: { Double($0.time) }, older: list.older, pick: pick,
          forget: { list.forget($0) }
        ) { page in
          HistoryLabel(visit: page, when: HistoryWords.time(page.date, calendar: .current))
        }
        if list.forgotten != nil {
          UndoChip { undo(list) }
            .frame(maxWidth: .infinity)
            .frame(height: Listed.row)
            .transition(.opacity)
        }
        foot(list)
      } else if list?.loaded != false {
        NothingYet(kept: "Pages you open on this phone are kept here.")
        if let list, list.forgotten != nil {
          UndoChip { undo(list) }
            .frame(maxWidth: .infinity)
            .frame(height: Listed.row)
            .transition(.opacity)
        }
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .animation(Motion.quick, value: list?.forgotten?.id)
    .animation(Motion.quick, value: list?.nothingKept)
    .task { list?.open() }
    .onChange(of: list?.forgotten?.id) { _, new in
      if new != nil { AccessibilityNotification.Announcement("Forgotten").post() }
    }
  }

  private func foot(_ list: HistoryList) -> some View {
    @Bindable var list = list
    return ListFoot(query: $list.query, prompt: "Search history") {
      Menu {
        ForEach(HistorySpan.allCases, id: \.self) { span in
          Button(span.title) { list.forget(span) }
        }
        Divider()
        Button("Everything…", role: .destructive) { asksEverything = true }
      } label: {
        TrashPlate(label: "Forget history")
      }
      .menuOrder(.fixed)
      .buttonStyle(PressStyle())
      .confirmationDialog("Forget everything?", isPresented: $asksEverything, titleVisibility: .visible) {
        Button("Forget Everything", role: .destructive) { list.forgetEverything() }
        Button("Cancel", role: .cancel) {}
      } message: {
        Text("This phone forgets every page it has been to. Your open tabs stay.")
      }
    }
  }

  private func pick(_ page: Visit) {
    if swiped != nil {
      withAnimation(Motion.settle) { swiped = nil }
    } else {
      browser.revisit(page)
    }
  }

  private func undo(_ list: HistoryList) {
    swiped = nil
    list.undo()
  }
}

struct ListFoot<Trash: View>: View {
  @Binding var query: String
  let prompt: String
  @ViewBuilder var trash: Trash

  @Environment(\.palette) private var palette
  @FocusState private var focused: Bool

  var body: some View {
    HStack(spacing: Dock.gap) {
      HStack(spacing: Column.gap) {
        Image(systemName: "magnifyingglass")
          .font(.system(size: 17, weight: .medium))
          .foregroundStyle(palette.soft)
          .frame(width: Column.icon)
          .accessibilityHidden(true)
        TextField("", text: $query, prompt: Text(prompt).foregroundStyle(palette.soft))
          .focused($focused)
          .scaled(17)
          .tint(palette.accent)
          .textInputAutocapitalization(.never)
          .autocorrectionDisabled()
          .submitLabel(.search)
          .onSubmit { focused = false }
          .accessibilityLabel(prompt)
        if !query.isEmpty {
          Button {
            query = ""
          } label: {
            Image(systemName: "xmark.circle.fill")
              .font(.system(size: 18))
              .foregroundStyle(palette.soft)
              .frame(width: 44, height: 44)
              .contentShape(.rect)
          }
          .padding(.trailing, -12)
          .accessibilityLabel("Clear")
        }
      }
      .padding(.horizontal, Column.inset)
      .frame(height: Dock.field)
      .background(palette.plate, in: .capsule)
      .contentShape(.rect)
      .onTapGesture { focused = true }

      trash
    }
    .padding(.top, 8)
    .dynamicTypeSize(...DynamicTypeSize.accessibility1)
  }
}

struct TrashPlate: View {
  let label: String

  @Environment(\.palette) private var palette

  var body: some View {
    Image(systemName: "trash")
      .font(.system(size: 17, weight: .medium))
      .foregroundStyle(palette.text)
      .frame(width: Dock.field, height: Dock.field)
      .background(palette.plate, in: .circle)
      .contentShape(.circle)
      .accessibilityLabel(label)
  }
}

struct ListedDay<Item> {
  let start: Date
  let rows: [Item]
}

struct DayRows<Item: Identifiable, Label: View>: View {
  let days: [ListedDay<Item>]
  let kept: (rows: Int, days: Int)
  let changes: Int
  let nothing: String
  @Binding var swiped: Item.ID?
  let order: (Item) -> Double
  var older: () -> Void = {}
  let pick: (Item) -> Void
  let forget: (Item) -> Void
  var action: (Item) -> (word: String, symbol: String) = { _ in ("Forget", "trash") }
  @ViewBuilder var label: (Item) -> Label

  @Environment(\.palette) private var palette
  @State private var place = ScrollPosition()
  @State private var scroll = Scroll()

  private final class Scroll {
    var top: CGFloat = 0
    var room: CGFloat = 0
  }

  var body: some View {
    let now = Date.now
    let calendar = Calendar.current
    ScrollView(.vertical) {
      LazyVStack(alignment: .leading, spacing: 0) {
        if days.isEmpty {
          Text(nothing)
            .scaled(16, relativeTo: .callout)
            .foregroundStyle(palette.soft)
            .padding(.horizontal, Column.inset)
            .frame(minHeight: Listed.row)
            .upright()
        }
        ForEach(days.reversed(), id: \.start) { day in
          ForEach(day.rows.reversed()) { item in
            let action = action(item)
            SwipedAside(
              isAside: swiped == item.id,
              stand: { aside in swiped = aside ? item.id : swiped == item.id ? nil : swiped },
              word: action.word, symbol: action.symbol,
              forget: { drop(item) }
            ) {
              Button {
                pick(item)
              } label: {
                label(item)
              }
              .buttonStyle(RowStyle())
              .accessibilityAction(named: Text(action.word)) { drop(item) }
            }
            .upright()
            .accessibilitySortPriority(order(item))
          }
          Text(HistoryWords.heading(day.start, now: now, calendar: calendar))
            .scaled(13, .semibold, relativeTo: .footnote)
            .foregroundStyle(palette.soft)
            .lineLimit(1)
            .padding(.horizontal, Column.inset)
            .padding(.bottom, 4)
            .frame(maxWidth: .infinity, alignment: .bottomLeading)
            .frame(height: Listed.heading, alignment: .bottomLeading)
            .accessibilityAddTraits(.isHeader)
            .upright()
            .accessibilitySortPriority(day.rows.last.map { order($0) + 0.5 } ?? 0)
        }
        Color.clear
          .frame(height: 1)
          .onAppear(perform: older)
      }
      .frame(maxWidth: .infinity, alignment: .leading)
      .animation(Motion.quick, value: changes)
    }
    .scrollPosition($place)
    .scrollBounceBehavior(.basedOnSize)
    .scrollIndicators(.hidden)
    .onScrollGeometryChange(for: [CGFloat].self) { [$0.contentOffset.y, $0.containerSize.height] } action: { _, new in
      scroll.top = new[0]
      scroll.room = new[1]
    }
    .onScrollPhaseChange { _, phase in
      if phase == .interacting, swiped != nil {
        withAnimation(Motion.settle) { swiped = nil }
      }
    }
    .accessibilityScrollAction { edge in
      let step = scroll.room * 0.8
      switch edge {
      case .top: place.scrollTo(y: scroll.top + step)
      case .bottom: place.scrollTo(y: max(0, scroll.top - step))
      default: break
      }
    }
    .upright()
    .overlay(alignment: .top) {
      LinearGradient(colors: [palette.overlay, palette.overlay.opacity(0)], startPoint: .top, endPoint: .bottom)
        .frame(height: 12)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
    .frame(maxHeight: CGFloat(kept.rows) * Listed.row + CGFloat(kept.days) * Listed.heading + 1, alignment: .bottom)
  }

  private func drop(_ item: Item) {
    swiped = nil
    forget(item)
  }
}

extension View {
  fileprivate func upright() -> some View {
    scaleEffect(x: 1, y: -1)
  }
}

private struct SwipedAside<Row: View>: View {
  let isAside: Bool
  let stand: (Bool) -> Void
  let word: String
  let symbol: String
  let forget: () -> Void
  @ViewBuilder var row: Row

  @Environment(\.palette) private var palette
  @State private var drag: CGFloat = 0
  @State private var width: CGFloat = 0

  var body: some View {
    let aside = max(0, (isAside ? Listed.swipe : 0) - drag)
    row
      .offset(x: -aside)
      .background(alignment: .trailing) {
        if aside > 0 {
          Button(action: forget) {
            HStack(spacing: 6) {
              Image(systemName: symbol)
                .font(.system(size: 14, weight: .semibold))
              Text(word)
                .scaled(14, .semibold, relativeTo: .footnote)
                .lineLimit(1)
            }
            .fixedSize()
            .foregroundStyle(.white)
            .frame(width: max(0, aside - Listed.swipeGap), height: Listed.row - 6)
            .background(palette.red)
            .clipShape(.rect(cornerRadius: 12, style: .continuous))
            .contentShape(.rect)
          }
          .buttonStyle(PressStyle())
          .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        }
      }
      .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
      .gesture(Sideways(moved: { drag = $0 }, ended: release))
      .sensoryFeedback(.impact(weight: .medium), trigger: width > 0 && aside > width * Listed.fullSwipe)
  }

  private func release(_ distance: CGFloat, _ speed: CGFloat) {
    let rest: CGFloat = isAside ? Listed.swipe : 0
    if width > 0, rest - distance > width * Listed.fullSwipe {
      forget()
    } else {
      withAnimation(Motion.settle) {
        drag = 0
        stand(rest - distance - speed * 0.15 > Listed.swipe / 2)
      }
    }
  }
}

struct UndoChip: View {
  let undo: () -> Void

  @Environment(\.palette) private var palette

  var body: some View {
    Button(action: undo) {
      HStack(spacing: 10) {
        Text("Forgotten")
          .foregroundStyle(palette.soft)
        Text("Undo")
          .fontWeight(.semibold)
          .foregroundStyle(palette.text)
      }
      .scaled(15, .medium, relativeTo: .subheadline)
      .lineLimit(1)
      .padding(.horizontal, 16)
      .frame(height: 40)
      .background(palette.plate, in: .capsule)
      .frame(height: 44)
      .contentShape(.capsule)
    }
    .buttonStyle(PressStyle())
    .dynamicTypeSize(...DynamicTypeSize.accessibility1)
    .accessibilityLabel("Undo forgetting")
  }
}

struct NothingYet: View {
  let kept: String

  @Environment(\.palette) private var palette

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text("Nothing here yet")
        .scaled(20, .semibold, relativeTo: .title3)
      Text(kept)
        .scaled(16, relativeTo: .callout)
        .foregroundStyle(palette.soft)
    }
    .padding(.horizontal, Column.inset)
    .padding(.top, 6)
    .padding(.bottom, 20)
  }
}
