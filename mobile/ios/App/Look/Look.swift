import IloSync
import SwiftUI

extension Color {
  nonisolated init(hex: UInt32, opacity: Double = 1) {
    self.init(
      .sRGB, red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255, blue: Double(hex & 0xFF) / 255,
      opacity: opacity)
  }
}

nonisolated struct Palette: Equatable, Sendable {
  static let ink = Color(hex: 0x16140F)
  static let paper = Color(hex: 0xF3F0E8)

  var dark = true
  var accent = Color(hex: 0x57B97A)
  var isPrivate = false

  init() {}

  init(privateIn space: SyncedSpace?) {
    self.init(.dark, space: space)
    isPrivate = true
  }

  init(_ scheme: ColorScheme, space: SyncedSpace?) {
    dark = scheme == .dark
    accent = space?.color.map { Color(hex: $0) } ?? Color(hex: dark ? 0x57B97A : 0x289054)
  }

  var text: Color { dark ? Self.paper : Self.ink }
  var soft: Color { text.opacity(isPrivate ? 0.62 : 0.6) }
  var faint: Color { text.opacity(0.25) }
  private var base: Color { dark ? Color(hex: 0x131313) : Self.paper }
  var groundTop: Color { isPrivate ? Self.ink : base.mix(with: accent, by: 0.20, in: .device) }
  var groundBottom: Color { isPrivate ? Self.ink : base.mix(with: accent, by: 0.07, in: .device) }
  var overlay: Color { Color(hex: dark ? 0x1F1D17 : 0xFBF9F4) }
  var tinted: Color { isPrivate ? Self.ink : overlay.mix(with: accent, by: dark ? 0.36 : 0.26, in: .device) }
  var plate: Color { dark ? .white.opacity(0.10) : Self.ink.opacity(0.07) }
  var button: Color { dark ? .white.opacity(0.14) : Self.ink.opacity(0.09) }
  var rim: Color { dark ? .white.opacity(0.10) : Self.ink.opacity(0.10) }
  var shadow: Color { .black.opacity(dark ? 0.35 : 0.14) }
  var cardShadow: Color { .black.opacity(dark ? 0.22 : 0.12) }
  var red: Color { Color(hex: dark ? 0xE1676F : 0xC9414B) }
  static let closePlate = Color(hex: 0x1E2026, opacity: 0.62)
  static let dim = Color(hex: 0x0A0E14, opacity: 0.35)
  var alarm: Color { Color(hex: dark ? 0xE1676F : 0xC9414B) }
}

extension EnvironmentValues {
  var low: Bool { verticalSizeClass == .compact }
  @Entry var pageShape = CGSize.zero
  @Entry var palette = Palette()
}

nonisolated enum PrivateMark {
  static let symbol = "eye.slash"
  static let onBar: CGFloat = 13
  static let barGap: CGFloat = 6
  static let onCard: CGFloat = 20
  static let plate: CGFloat = 44
  static let plateRadius: CGFloat = 11
  static let plateFill = 0.10
  static let cardRim = 0.16
  static let cardGlyph = 0.78
  static let cardShadow = Color.black.opacity(0.22)
  static let cardShadowRadius: CGFloat = 6
  static let cardShadowDrop: CGFloat = 4
  static let heading: CGFloat = 24
  static let headingGlyph: CGFloat = 19
  static let headingGap: CGFloat = 10
  static let wordsGap: CGFloat = 8
  static let side: CGFloat = 24
  static let overField: CGFloat = 26
  static let barInk = 0.88
  static let fieldPaper = 0.12
}

nonisolated enum States {
  static let title: CGFloat = 24
  static let text: CGFloat = 16
  static let mono: CGFloat = 13
  static let lineGap: CGFloat = 4
  static let textGap: CGFloat = 8
  static let factsGap: CGFloat = 12
  static let buttonGap: CGFloat = 24
  static let between: CGFloat = 8
  static let chipGap: CGFloat = 9
  static let underChip: CGFloat = 5
  static let overBar: CGFloat = 16
  static let noteGap: CGFloat = 12
  static let brokenLock = "lock.slash"
  static let onBar: CGFloat = 12
  static let onCard = PrivateMark.onCard
  static let plate = PrivateMark.plate
  static let plateRadius = PrivateMark.plateRadius
  static let swipe: CGFloat = 24
  static let swipeAcross: CGFloat = 80
  static let swipeEdge: CGFloat = 28
}

nonisolated enum Bar {
  static let height: CGFloat = 52
  static let gap: CGFloat = 8
  static let side: CGFloat = 12
  static let radius: CGFloat = 18
  static let small: CGFloat = 32
  static let smallInset: CGFloat = 18
  static let clear: CGFloat = 16
  static let smallClear: CGFloat = 12
  static func smallFoot(band: CGFloat) -> CGFloat {
    band > 0 ? 16 : 6
  }
  static let smallReach = CGSize(width: 24, height: 10)
  static let nameInset: CGFloat = 49
  static let loadedLine: CGFloat = 2
}

nonisolated enum Card {
  static let pictureHeight: CGFloat = 200
  static let radius: CGFloat = 18
  static let side: CGFloat = 16
  static let columnGap: CGFloat = 12
  static let rowGap: CGFloat = 16
  static let ring: CGFloat = 3
  static let close: CGFloat = 24
  static let closeInset: CGFloat = 7
  static let touch: CGFloat = 44

  static let least: CGFloat = 176

  static func across(in width: CGFloat) -> Int {
    max(2, Int((width - 2 * side + columnGap) / (least + columnGap)))
  }

  static func picture(width: CGFloat, page: CGSize) -> CGFloat {
    guard page.width > 0, page.height > 0 else { return pictureHeight }
    return min(pictureHeight, width * page.height / page.width)
  }

  static func width(in width: CGFloat) -> CGFloat {
    let across = CGFloat(across(in: width))
    return max(1, (width - 2 * side - (across - 1) * columnGap) / across)
  }
}

nonisolated enum Dock {
  static let margin: CGFloat = 8
  static let radius: CGFloat = 40
  static let top: CGFloat = 14
  static let inset: CGFloat = 10
  static let field: CGFloat = 48
  static let gap: CGFloat = 8
  static let tile: CGFloat = 54
  static let tileRadius: CGFloat = 16
  static let tileIcon: CGFloat = 30
  static let tileLabel: CGFloat = 66
  static let across = 5
  static let pitch: CGFloat = 72
  static let rowGap: CGFloat = 10
  static let pinsFoot: CGFloat = 12

  static let swipe: CGFloat = 90
  static let moreIcon: CGFloat = 22
  static let listHeight: CGFloat = 420
  static let hiddenHeight: CGFloat = 192

  enum Rows: Equatable {
    case none
    case fixed(Int)
  }

  static func rows(for tiles: Int) -> Rows {
    if tiles <= 0 { return .none }
    return .fixed(min(2, (tiles + across - 1) / across))
  }
}

nonisolated enum Ring {
  static let width: CGFloat = 2.8
  static let rowWidth: CGFloat = 2.5
  static let inset: CGFloat = 1
  static let row: CGFloat = 34
  static let track = 0.16
  static let tick = Duration.seconds(2)
  static let turn = 1.1
  static let swipe: CGFloat = 104
  static let swipeThrough: CGFloat = 220
}

nonisolated enum SaveOffer {
  static let stands: TimeInterval = 8
  static let saved: TimeInterval = 1
}

nonisolated enum Column {
  static let widest: CGFloat = 440
  static let side: CGFloat = 12
  static let inset: CGFloat = 12
  static let icon: CGFloat = 20
  static let gap: CGFloat = 12
}

nonisolated enum Listed {
  static let row: CGFloat = 50
  static let heading: CGFloat = 36
  static let headroom: CGFloat = 44
  static let swipe: CGFloat = 104
  static let swipeGap: CGFloat = 8
  static let fullSwipe: CGFloat = 0.6
}

nonisolated enum Motion {
  static let page = Animation.spring(response: 0.42, dampingFraction: 0.88)
  static let sheet = Animation.spring(response: sheetResponse, dampingFraction: 1)
  static let settle = Animation.spring(response: settleResponse, dampingFraction: settleDamping)
  static let quick = Animation.easeOut(duration: quickDuration)
  static let settleResponse = 0.3
  static let settleDamping = 0.8
  static let quickDuration = 0.18
  static let sheetResponse = 0.34
  static let sheetRest = Spring(response: sheetResponse, dampingRatio: 1).settlingDuration
  static let keyboard = Animation.interpolatingSpring(mass: 3, stiffness: 1000, damping: 500)

  static let finger = Animation.interactiveSpring(response: 0.08, dampingFraction: 1)

  static func resist(_ distance: CGFloat, over length: CGFloat = 300) -> CGFloat {
    let sign: CGFloat = distance < 0 ? -1 : 1
    return sign * (abs(distance) * length * 0.55) / (length + 0.55 * abs(distance))
  }
}

private struct ScaledType: ViewModifier {
  @ScaledMetric private var size: CGFloat
  private let weight: Font.Weight
  private let design: Font.Design

  init(size: CGFloat, weight: Font.Weight, design: Font.Design, style: Font.TextStyle) {
    _size = ScaledMetric(wrappedValue: size, relativeTo: style)
    self.weight = weight
    self.design = design
  }

  func body(content: Content) -> some View {
    content.font(.system(size: size, weight: weight, design: design))
  }
}

extension View {
  func scaled(
    _ size: CGFloat, _ weight: Font.Weight = .regular, design: Font.Design = .default, relativeTo style: Font.TextStyle = .body
  ) -> some View {
    modifier(ScaledType(size: size, weight: weight, design: design, style: style))
  }
}

private struct PrivateChrome: ViewModifier {
  let on: Bool

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    content.environment(\.palette, on ? Palette(privateIn: browser.currentSpace) : palette)
  }
}

extension View {
  func privateChrome(_ on: Bool) -> some View {
    modifier(PrivateChrome(on: on))
  }
}

struct Ground: View {
  @Environment(\.palette) private var palette

  var body: some View {
    LinearGradient(colors: [palette.groundTop, palette.groundBottom], startPoint: .top, endPoint: .bottom)
      .ignoresSafeArea()
  }
}
