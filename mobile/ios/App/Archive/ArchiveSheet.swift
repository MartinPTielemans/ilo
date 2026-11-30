import SwiftUI

struct ArchiveSheet: View {
  let archive: Archive?

  @Environment(Browser.self) private var browser
  @State private var query = ""
  @State private var swiped: ArchivedTab.ID?
  @State private var asksEverything = false
  @State private var changes = 0

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Text("Archive")
        .scaled(20, .semibold, relativeTo: .title3)
        .padding(.horizontal, Column.inset)
        .padding(.vertical, 8)
        .accessibilityAddTraits(.isHeader)

      if let archive, !archive.tabs.isEmpty {
        let calendar = Calendar.current
        let all = ArchiveDay.days(of: archive.tabs, calendar: calendar)
        let days = query.isEmpty ? all : ArchiveDay.days(of: archive.found(query), calendar: calendar)
        DayRows(
          days: days.map { ListedDay(start: $0.start, rows: $0.tabs) }, kept: (archive.tabs.count, all.count), changes: changes,
          nothing: "Nothing in the archive matches", swiped: $swiped, order: { $0.date.timeIntervalSince1970 }, pick: pick,
          forget: forget,
          action: { $0.node == nil ? ("Forget", "trash") : ("Close", "xmark") }
        ) { tab in
          HistoryLabel(url: tab.url, title: tab.title, label: tab.label, when: tab.word)
        }
        if archive.forgotten != nil { undoChip(archive) }
        ListFoot(query: $query, prompt: "Search the archive") {
          if archive.hasClosed {
            Button {
              asksEverything = true
            } label: {
              TrashPlate(label: "Forget closed tabs")
            }
            .buttonStyle(PressStyle())
            .confirmationDialog("Forget closed tabs?", isPresented: $asksEverything, titleVisibility: .visible) {
              Button("Forget Closed Tabs", role: .destructive) { archive.forgetClosed() }
              Button("Cancel", role: .cancel) {}
            } message: {
              Text("This phone forgets the tabs marked Closed. Unseen tabs stay.")
            }
          }
        }
      } else {
        NothingYet(kept: "Tabs nobody has looked at for a while wait here, and tabs you close are kept for 30 days.")
        if let archive, archive.forgotten != nil { undoChip(archive) }
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .animation(Motion.quick, value: archive?.forgotten?.id)
    .animation(Motion.quick, value: archive?.tabs.isEmpty)
    .onAppear { archive?.prune() }
    .onChange(of: archive?.forgotten?.id) { _, new in
      changes += 1
      if new != nil { AccessibilityNotification.Announcement("Forgotten").post() }
    }
  }

  private func undoChip(_ archive: Archive) -> some View {
    UndoChip {
      swiped = nil
      archive.undo()
    }
    .frame(maxWidth: .infinity)
    .frame(height: Listed.row)
    .transition(.opacity)
  }

  private func forget(_ tab: ArchivedTab) {
    browser.discard(tab)
    guard tab.node != nil else { return }
    changes += 1
    AccessibilityNotification.Announcement("Closed").post()
  }

  private func pick(_ tab: ArchivedTab) {
    if swiped != nil {
      withAnimation(Motion.settle) { swiped = nil }
    } else {
      browser.restore(tab)
    }
  }
}

struct ArchiveSetting: View {
  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    @Bindable var settings = browser.settings
    Menu {
      Picker("Archive tabs after", selection: $settings.archiveAfter) {
        ForEach(ArchiveAfter.allCases) { after in
          Text(after.title).tag(after)
        }
      }
    } label: {
      HStack(spacing: Column.gap) {
        RowLabel(title: "Archive tabs after") {
          Image(systemName: "archivebox")
            .settingsIcon()
        }
        Text(settings.archiveAfter.title)
          .scaled(16, relativeTo: .callout)
          .foregroundStyle(palette.soft)
        Image(systemName: "chevron.up.chevron.down")
          .font(.system(size: 12, weight: .semibold))
          .foregroundStyle(palette.soft)
          .padding(.trailing, Column.inset)
      }
      .contentShape(.rect)
      .accessibilityElement(children: .ignore)
      .accessibilityLabel("Archive tabs after")
      .accessibilityValue(settings.archiveAfter.title)
    }
    .menuOrder(.fixed)
    .buttonStyle(RowStyle())
    .onChange(of: settings.archiveAfter) {
      Task { await browser.archiveUnseen() }
    }
  }
}

struct ArchiveNote: View {
  let view: () -> Void

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  var body: some View {
    let count = browser.settings.archiveNote
    if count > 0 {
      HStack(spacing: 0) {
        Text(count == 1 ? "1 unseen tab went to the archive" : "\(count) unseen tabs went to the archive")
          .scaled(15, .medium, relativeTo: .subheadline)
          .lineLimit(1)
          .minimumScaleFactor(0.8)
          .padding(.leading, 16)
          .padding(.trailing, 4)
        Button("View") {
          view()
          browser.settings.answerArchiveNote()
          browser.sheet = .archive
        }
        .buttonStyle(ChipStyle(trailing: 0))
        Button {
          browser.settings.answerArchiveNote()
        } label: {
          Image(systemName: "xmark")
            .font(.system(size: 11, weight: .semibold))
            .foregroundStyle(palette.glassSoft)
            .frame(width: 38, height: 44)
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle())
        .accessibilityLabel("Don't show again")
      }
      .foregroundStyle(palette.glassText)
      .chipGlass()
      .padding(.bottom, Dock.gap)
      .dynamicTypeSize(...DynamicTypeSize.accessibility1)
      .transition(.identity)
    }
  }
}
