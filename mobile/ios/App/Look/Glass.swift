import SwiftUI

extension Bar {
  static let round = height / 2
  static let smallLabel: CGFloat = 13.0 / 17
  static let labelWeight = Font.Weight.medium
}

nonisolated enum SheetGround {
  case plain
  case glass
  case solid
}

extension Palette {
  var glassText: Color { isPrivate ? Self.paper : .primary }
  var glassSoft: Color { isPrivate ? Self.paper.opacity(0.55) : .secondary }
  var glassButton: Color { isPrivate ? Self.paper.opacity(0.16) : .primary.opacity(dark ? 0.14 : 0.09) }
  var dockFill: Color { .primary.opacity(dark ? 0.09 : 0.06) }

  var pageGlass: Glass { .regular.tint(pageTint) }

  var pageTint: Color {
    isPrivate ? Self.ink.opacity(PrivateMark.barInk) : accent.opacity(0.16)
  }

  @MainActor var pageGlassEffect: UIGlassEffect {
    let glass = UIGlassEffect(style: .regular)
    glass.tintColor = UIColor(pageTint)
    return glass
  }

  var groundGlass: Glass {
    if isPrivate { return .regular.tint(Self.paper.opacity(PrivateMark.fieldPaper)) }
    return dark ? .regular.tint(Self.paper.opacity(0.16)) : .regular.tint(accent.opacity(0.10))
  }
}

struct GlassGroup<Content: View>: View {
  @ViewBuilder var content: Content

  var body: some View {
    GlassEffectContainer(spacing: 0) { content }
  }
}

extension EnvironmentValues {
  @Entry var glassAway = false
}

private struct BarGlass: ViewModifier {
  let tinted: Bool
  let lit: Bool
  let floats: Bool

  @Environment(\.palette) private var palette
  @Environment(\.glassAway) private var away

  func body(content: Content) -> some View {
    if floats {
      content
        .opacity(away ? 0 : 1)
        .glassEffect(away ? .identity : glass, in: .capsule)
        .glassEffectTransition(.materialize)
    } else {
      content
        .background(lit ? palette.accent : tinted ? palette.tinted : palette.overlay, in: .rect(cornerRadius: Bar.round, style: .continuous))
    }
  }

  private var glass: Glass {
    if lit { return .regular.tint(palette.accent) }
    return tinted ? palette.pageGlass : palette.groundGlass
  }
}

private struct DockGlass: ViewModifier {
  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    content.glassEffect(palette.groundGlass, in: .rect(cornerRadius: Dock.radius, style: .continuous))
  }
}

private struct BarShown: ViewModifier {
  let shown: Bool
  let touch: Bool

  @Environment(\.glassAway) private var away

  func body(content: Content) -> some View {
    content
      .environment(\.glassAway, away || !shown)
      .allowsHitTesting(touch)
      .accessibilityHidden(!shown)
  }
}

private struct FieldGlass: ViewModifier {
  let open: Bool
  let apart: Bool
  let docked: Bool
  let tap: () -> Void

  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    if docked {
      content
        .padding(.horizontal, open ? Column.inset : 8)
        .frame(height: Dock.field)
        .contentShape(.rect)
        .onTapGesture(perform: tap)
        .background(palette.dockFill, in: .capsule)
    } else {
      let short = apart ? Bar.height + Bar.gap : 0
      content
        .padding(.horizontal, open ? Column.inset : 10)
        .frame(height: Bar.height)
        .contentShape(.rect)
        .onTapGesture(perform: tap)
        .padding(.trailing, -short)
        .glassEffect(palette.groundGlass, in: .capsule)
        .padding(.trailing, short)
        .padding(.horizontal, Bar.side)
        .padding(.bottom, Bar.gap)
    }
  }
}

private let sheetRunOn: CGFloat = 200

private struct RoundPlate: ViewModifier {
  let apart: Bool

  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    if apart {
      content.glassEffect(palette.groundGlass, in: Circle().inset(by: (34 - Bar.height) / 2))
    } else {
      content.background(palette.glassButton, in: .circle)
    }
  }
}

private struct SheetGlass: ViewModifier {
  let ground: SheetGround
  let shadow: Color

  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    if ground == .glass {
      content
        .padding(.bottom, sheetRunOn)
        .glassEffect(.regular, in: .rect(topLeadingRadius: 24, topTrailingRadius: 24, style: .continuous))
        .padding(.bottom, -sheetRunOn)
    } else {
      content.background {
        UnevenRoundedRectangle(topLeadingRadius: 24, topTrailingRadius: 24, style: .continuous)
          .fill(palette.overlay)
          .overlay { UnevenRoundedRectangle(topLeadingRadius: 24, topTrailingRadius: 24, style: .continuous).strokeBorder(palette.rim) }
          .shadow(color: shadow, radius: 12, y: -2)
          .padding(.bottom, -600)
      }
    }
  }
}

private struct MainButton: ViewModifier {
  @Environment(\.palette) private var palette

  func body(content: Content) -> some View {
    content
      .buttonStyle(.glassProminent)
      .buttonSizing(.flexible)
      .controlSize(.large)
      .tint(Palette(palette.dark ? .dark : .light, space: nil).accent)
      .scaled(17, .semibold)
      .foregroundStyle(Palette.ink)
  }
}

extension View {
  func barGlass(tinted: Bool = false, lit: Bool = false, floats: Bool = true) -> some View {
    modifier(BarGlass(tinted: tinted, lit: lit, floats: floats))
  }

  func barShown(_ shown: Bool, touch: Bool? = nil) -> some View {
    modifier(BarShown(shown: shown, touch: touch ?? shown))
  }

  func chipGlass() -> some View {
    glassEffect(.regular, in: .capsule)
  }

  func dockGlass() -> some View {
    modifier(DockGlass())
  }

  func fieldGlass(open: Bool, apart: Bool, docked: Bool = false, tap: @escaping () -> Void) -> some View {
    modifier(FieldGlass(open: open, apart: apart, docked: docked, tap: tap))
  }

  func roundPlate(apart: Bool) -> some View {
    modifier(RoundPlate(apart: apart))
  }

  @ViewBuilder
  func standsApart(_ apart: Bool) -> some View {
    if apart {
      padding(.leading, 19).padding(.trailing, -1)
    } else {
      self
    }
  }

  func sheetGround(_ ground: SheetGround, shadow: Color = .clear) -> some View {
    modifier(SheetGlass(ground: ground, shadow: shadow))
  }

  func mainButton() -> some View {
    modifier(MainButton())
  }
}
