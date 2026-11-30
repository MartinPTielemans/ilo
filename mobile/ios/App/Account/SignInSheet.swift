import IloSync
import SwiftUI
import WebKit

extension AccountError {
  var sentence: String {
    switch self {
    case .server(let said): said
    case .wrongWords: "Those words don't open this account. Check them against the ones you saved."
    case .signedOut: "This phone was signed out. Sign in again."
    }
  }
}

private func sentence(for error: any Error) -> String {
  (error as? AccountError)?.sentence ?? error.localizedDescription
}

struct SignInSheet: View {
  @Environment(Browser.self) private var browser
  @Environment(PhoneAccount.self) private var phone
  @State private var page: SignInPage?
  @State private var problem: String?
  @State private var working = false

  var body: some View {
    let phase = phone.accountPhase
    SheetRows {
      VStack(alignment: .leading, spacing: 0) {
        switch phase {
        case .signedOut:
          ServerStep(problem: problem, working: working) { server in
            problem = nil
            page = phone.beginSignIn(server: server)
          }
        case .needsSecret:
          if case .waiting(let code) = phone.pairing {
            PairingStep(code: code)
          } else {
            WordsStep()
          }
        case .starting, .ready:
          StartingStep()
        }
      }
    }
    .padding(.top, 6)
    .animation(Motion.quick, value: phase)
    .animation(Motion.quick, value: phone.pairing)
    .onChange(of: phase) {
      if phase == .ready { browser.sheet = nil }
    }
    .fullScreenCover(isPresented: Binding(get: { page != nil }, set: { if !$0 { page = nil } })) {
      if let page {
        SignInWeb(page: page) { redirect in
          self.page = nil
          if let redirect { finish(redirect) }
        }
      }
    }
  }

  private func finish(_ redirect: URL) {
    working = true
    Task {
      do {
        try await phone.finishSignIn(redirect: redirect)
      } catch {
        problem = sentence(for: error)
      }
      working = false
    }
  }
}

private struct StepHead: View {
  let title: String
  let text: String

  @Environment(\.palette) private var palette

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text(title)
        .scaled(20, .semibold, relativeTo: .title3)
        .accessibilityAddTraits(.isHeader)
      Text(text)
        .scaled(15, relativeTo: .subheadline)
        .foregroundStyle(palette.soft)
        .fixedSize(horizontal: false, vertical: true)
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(.horizontal, Column.inset)
    .padding(.bottom, 16)
  }
}

private struct ProblemLine: View {
  let text: String?

  var body: some View {
    if let text {
      Label(text, systemImage: "exclamationmark.circle")
        .scaled(15, relativeTo: .subheadline)
        .foregroundStyle(Color(hex: 0xE5484D))
        .padding(.horizontal, Column.inset)
        .padding(.bottom, 12)
        .transition(.opacity)
    }
  }
}

private struct QuietButton: View {
  let title: String
  let action: () -> Void

  @Environment(\.palette) private var palette

  var body: some View {
    Button(action: action) {
      Text(title)
        .scaled(15, relativeTo: .subheadline)
        .foregroundStyle(palette.soft)
        .frame(minWidth: 44, minHeight: 44)
        .contentShape(.rect)
    }
  }
}

private struct ServerStep: View {
  let problem: String?
  let working: Bool
  let begin: (URL) -> Void

  @Environment(PhoneAccount.self) private var phone
  @Environment(\.palette) private var palette
  @State private var ownServer = false
  @State private var address = ""
  @State private var notAnAddress = false
  @FocusState private var focused: Bool

  var body: some View {
    StepHead(title: "Sign in", text: "Your Spaces and tabs sync between this phone and ilo on your computer.")
    ProblemLine(text: notAnAddress ? "That isn't a server's address." : problem ?? phone.accountProblem)

    if ownServer {
      TextField("", text: $address, prompt: Text(verbatim: "https://sync.example.org").foregroundStyle(palette.faint))
        .focused($focused)
        .scaled(17)
        .keyboardType(.URL)
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .tint(palette.accent)
        .padding(.horizontal, Column.inset)
        .frame(minHeight: Bar.height)
        .background(palette.plate, in: .rect(cornerRadius: Bar.radius, style: .continuous))
        .padding(.bottom, 8)
        .accessibilityLabel("Server address")
        .submitLabel(.go)
        .onSubmit(submit)
        .onChange(of: address) { notAnAddress = false }
        .transition(.opacity)
    }

    Button(working ? "Signing in…" : "Sign in", action: submit)
      .mainButton()
      .disabled(working)

    QuietButton(title: ownServer ? "Use ilo's server" : "Use your own server") {
      notAnAddress = false
      withAnimation(Motion.quick) { ownServer.toggle() }
      focused = ownServer
    }
    .frame(maxWidth: .infinity)
  }

  private var server: URL? {
    guard ownServer else { return phone.standardServer }
    let text = address.trimmingCharacters(in: .whitespaces)
    let url = URL(string: text.contains("://") ? text : "https://" + text)
    return url?.host() == nil ? nil : url
  }

  private func submit() {
    guard let server else {
      notAnAddress = true
      return
    }
    focused = false
    begin(server)
  }
}

private struct WordsStep: View {
  @Environment(Browser.self) private var browser
  @Environment(PhoneAccount.self) private var phone
  @Environment(\.palette) private var palette
  @State private var text = ""
  @State private var problem: String?
  @State private var working = false
  @FocusState private var focused: Bool

  var body: some View {
    let lookup = phone.words(startingWith:)
    let entry = RecoveryEntry(text)
    let entered = entry.entered(lookup)
    let unknown = entry.unknown(lookup)
    let suggestions = entry.suggestions(lookup)
    let complete = entry.words.count == RecoveryEntry.count && entered == RecoveryEntry.count

    StepHead(
      title: "Recovery words",
      text: "Your Spaces are encrypted. Type the 24 words you saved when you set ilo up, or pair with a device that's signed in.")
    ProblemLine(
      text: problem ?? unknown.map { "“\($0)” isn't one of the words." }
        ?? (phone.pairing == .refused ? "Your other device said no." : phone.accountProblem))

    TextField("", text: $text, prompt: Text("Type or paste your words").foregroundStyle(palette.faint), axis: .vertical)
      .focused($focused)
      .scaled(18)
      .lineLimit(2...5)
      .keyboardType(.asciiCapable)
      .textInputAutocapitalization(.never)
      .autocorrectionDisabled()
      .privacySensitive()
      .tint(palette.accent)
      .padding(.horizontal, Column.inset)
      .padding(.vertical, 14)
      .background(palette.plate, in: .rect(cornerRadius: Bar.radius, style: .continuous))
      .accessibilityLabel("Recovery words")
      .submitLabel(.go)
      .onChange(of: text) { old, new in
        problem = nil
        guard new.contains(where: \.isNewline) else { return }
        if new.filter({ !$0.isNewline }) == old {
          text = old
          if complete, !working { submit() }
        } else {
          text = new.split(whereSeparator: \.isNewline).joined(separator: " ")
        }
      }

    Group {
      if complete {
        Button(working ? "Opening…" : "Open my account", action: submit)
          .mainButton()
          .disabled(working)
      } else if !suggestions.isEmpty {
        ScrollView(.horizontal) {
          HStack(spacing: 8) {
            ForEach(suggestions, id: \.self) { word in
              Button(word) { text = entry.accepting(word) }
                .scaled(17, .medium)
                .foregroundStyle(palette.text)
                .padding(.horizontal, 14)
                .frame(height: 40)
                .background(palette.button, in: .rect(cornerRadius: 11, style: .continuous))
                .frame(height: Bar.height)
            }
          }
        }
        .scrollIndicators(.hidden)
      } else {
        Button("Pair with another device instead") {
          focused = false
          Task { await phone.requestPairing() }
        }
        .buttonStyle(PlateButtonStyle())
      }
    }
    .frame(height: Bar.height)
    .padding(.top, 8)

    HStack {
      Text("\(entered) of \(RecoveryEntry.count) words")
        .scaled(15, relativeTo: .subheadline)
        .monospacedDigit()
        .contentTransition(.numericText())
        .animation(Motion.quick, value: entered)
        .foregroundStyle(palette.soft)
      Spacer()
      SignOutButton()
    }
    .padding(.horizontal, Column.inset)
    .onAppear { focused = true }
  }

  private func submit() {
    let words = RecoveryEntry(text).words.joined(separator: " ")
    working = true
    Task {
      do {
        try await phone.enterRecoveryWords(words)
      } catch {
        problem = sentence(for: error)
      }
      working = false
    }
  }
}

private struct PairingStep: View {
  let code: String

  @Environment(PhoneAccount.self) private var phone
  @Environment(\.palette) private var palette

  var body: some View {
    StepHead(
      title: code.isEmpty ? "Open ilo on your computer" : "Check the code",
      text: code.isEmpty
        ? "A device that's signed in to your account asks whether to let this phone in."
        : "Your other device shows a code. Say yes there if it's this one.")
    if !code.isEmpty {
      Text(code)
        .scaled(34, .semibold, design: .monospaced, relativeTo: .largeTitle)
        .minimumScaleFactor(0.5)
        .lineLimit(1)
        .frame(maxWidth: .infinity)
        .padding(.vertical, 20)
        .padding(.horizontal, Column.inset)
        .background(palette.plate, in: .rect(cornerRadius: Bar.radius, style: .continuous))
        .accessibilityLabel("Code \(code.map(String.init).joined(separator: " "))")
        .transition(.opacity)
    }
    HStack(spacing: 10) {
      ProgressView()
      Text("Waiting for your other device")
        .scaled(15, relativeTo: .subheadline)
        .foregroundStyle(palette.soft)
    }
    .frame(maxWidth: .infinity, minHeight: 44)
    .padding(.vertical, 4)
    Button("Use recovery words instead") { phone.cancelPairing() }
      .buttonStyle(PlateButtonStyle())
  }
}

private struct StartingStep: View {
  @Environment(PhoneAccount.self) private var phone
  @Environment(\.palette) private var palette

  var body: some View {
    StepHead(title: "Getting your Spaces", text: phone.email)
    ProblemLine(text: phone.accountProblem)
    HStack {
      ProgressView()
      Spacer()
      SignOutButton()
    }
    .padding(.horizontal, Column.inset)
  }
}

private struct SignOutButton: View {
  @Environment(Browser.self) private var browser

  var body: some View {
    QuietButton(title: "Sign out") {
      browser.sheet = nil
      Task { await browser.signOut() }
    }
  }
}

struct OverKeyboard: ViewModifier {
  @State private var end: CGFloat = 0
  @State private var keyboard = CGFloat.infinity

  func body(content: Content) -> some View {
    Color.clear
      .overlay(alignment: .bottom) { content.padding(.bottom, max(0, end - keyboard)) }
      .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).maxY } action: { end = $0 }
      .ignoresSafeArea(.keyboard)
      .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
        guard let frame = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return }
        withAnimation(Motion.keyboard) { keyboard = frame.minY }
      }
  }
}

struct UnderFieldSheet: ViewModifier {
  let up: Bool
  @State private var keyboardUp = false
  @State private var leaving = false

  func body(content: Content) -> some View {
    content
      .ignoresSafeArea(.keyboard, edges: up || leaving ? .bottom : [])
      .onChange(of: up) { if !up { leaving = keyboardUp } }
      .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
        keyboardUp = true
        leaving = false
      }
      .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidHideNotification)) { _ in
        keyboardUp = false
        leaving = false
      }
  }
}

private struct SignInWeb: View {
  let page: SignInPage
  let done: (URL?) -> Void

  @Environment(\.palette) private var palette
  @State private var model: SignInModel?

  var body: some View {
    ZStack(alignment: .bottom) {
      if let model {
        SignInWebView(webView: model.webView)
          .ignoresSafeArea(edges: .bottom)
        if let failure = model.failure {
          VStack(alignment: .leading, spacing: 8) {
            Spacer()
            Text("The sign-in page didn't load")
              .scaled(24, .semibold, relativeTo: .title2)
            Text(failure)
              .scaled(16, relativeTo: .callout)
              .foregroundStyle(palette.soft)
            Button("Try Again") { model.load() }
              .buttonStyle(PlateButtonStyle())
              .padding(.top, 16)
          }
          .frame(maxWidth: .infinity, alignment: .leading)
          .padding(.horizontal, Column.side + Column.inset)
          .padding(.bottom, Bar.height + Bar.gap + 24)
          .foregroundStyle(palette.text)
          .background { Ground() }
        }
      }
      Pill {
        RoundButton(symbol: "xmark", label: "Close") { done(nil) }
        HostLabel(url: model?.url ?? page.url)
          .foregroundStyle(palette.text)
          .frame(maxWidth: .infinity)
        Color.clear.frame(width: 34)
      }
      .padding(.horizontal, Bar.side)
      .padding(.bottom, Bar.gap)
    }
    .background { Color(uiColor: model?.ground ?? .systemBackground).ignoresSafeArea() }
    .onAppear {
      if model == nil { model = SignInModel(page: page, done: done) }
    }
  }
}

private struct SignInWebView: UIViewRepresentable {
  let webView: WKWebView

  func makeUIView(context: Context) -> WKWebView { webView }
  func updateUIView(_ view: WKWebView, context: Context) {}
}

@Observable
private final class SignInModel: NSObject, WKNavigationDelegate {
  let webView: WKWebView
  private(set) var url: URL?
  private(set) var failure: String?
  private(set) var ground = UIColor.systemBackground
  @ObservationIgnored private let page: SignInPage
  @ObservationIgnored private let done: (URL?) -> Void

  init(page: SignInPage, done: @escaping (URL?) -> Void) {
    self.page = page
    self.done = done
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = .nonPersistent()
    webView = WKWebView(frame: .zero, configuration: configuration)
    webView.scrollView.contentInset.bottom = Bar.height + Bar.gap
    super.init()
    webView.navigationDelegate = self
    load()
  }

  func load() {
    failure = nil
    webView.load(URLRequest(url: page.url))
  }

  func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
    guard let url = action.request.url else { return .cancel }
    let redirect = page.redirect
    if url.scheme == redirect.scheme, url.host() == redirect.host(), url.port == redirect.port, url.path() == redirect.path() {
      webView.endEditing(true)
      done(url)
      return .cancel
    }
    return .allow
  }

  func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
    url = webView.url
    failure = nil
  }

  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    ground = webView.underPageBackgroundColor
  }

  func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: any Error) {
    let error = error as NSError
    if error.domain == NSURLErrorDomain, error.code == NSURLErrorCancelled { return }
    if error.domain == "WebKitErrorDomain", error.code == 102 { return }
    failure = error.localizedDescription
  }
}
