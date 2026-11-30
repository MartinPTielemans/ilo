import SwiftUI

nonisolated enum ContextButton: Hashable, Sendable {
  case downloads
  case translate(on: Bool)
  case reader

  static let most = 2

  static func pick(isArticle: Bool, translatable: Bool, translated: Bool, downloads: Bool) -> [ContextButton] {
    var buttons: [ContextButton] = []
    if downloads { buttons.append(.downloads) }
    if translatable || translated { buttons.append(.translate(on: translated)) }
    if isArticle { buttons.append(.reader) }
    return Array(buttons.prefix(most))
  }
}

struct ContextButtons: View {
  let tab: WebTab

  @Environment(Browser.self) private var browser
  @Environment(Reading.self) private var reading
  @Environment(\.palette) private var palette
  @Environment(\.accessibilityReduceMotion) private var reduceMotion

  var body: some View {
    let mark = browser.downloads.mark
    let buttons = ContextButton.pick(
      isArticle: reading.article?.isArticle == true, translatable: reading.translation != nil,
      translated: reading.translation?.isOn == true, downloads: mark != .none)
    HStack(spacing: Bar.gap) {
      ForEach(buttons, id: \.self) { button in
        plate(button, mark: mark)
          .transition(.opacity)
      }
    }
    .animation(reduceMotion ? Motion.quick : Motion.sheet, value: buttons)
  }

  @ViewBuilder
  private func plate(_ button: ContextButton, mark: DownloadMark) -> some View {
    switch button {
    case .downloads:
      Button {
        browser.sheet = .downloads
      } label: {
        ZStack {
          MarkGlyph(mark: mark, ticking: browser.downloads.ticking, resting: "arrow.down.to.line")
            .foregroundStyle(mark == .trouble ? palette.alarm : palette.glassText)
          MarkRing(mark: mark, size: Bar.height)
        }
        .modifier(Plate(lit: false))
      }
      .buttonStyle(PressStyle())
      .accessibilityLabel("Downloads")
      .accessibilityValue(mark.spoken)
    case .translate(let on):
      Button {
        Task { await reading.toggleTranslation(tab) }
      } label: {
        Image(systemName: "character.bubble").modifier(Plate(lit: on))
      }
      .buttonStyle(PressStyle())
      .accessibilityLabel(on ? "Show original" : "Translate")
    case .reader:
      Button {
        Task { await reading.openReader(tab) }
      } label: {
        Image(systemName: "text.justify.leading").modifier(Plate(lit: false))
      }
      .buttonStyle(PressStyle())
      .accessibilityLabel("Reader")
    }
  }
}

private struct Plate: ViewModifier {
  let lit: Bool

  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    content
      .font(.system(size: 17, weight: .semibold))
      .foregroundStyle(lit ? Palette.ink : palette.glassText)
      .frame(width: Bar.height, height: Bar.height)
      .barGlass(tinted: true, lit: lit)
      .contentShape(.rect)
  }
}
