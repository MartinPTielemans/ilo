import Foundation
import NaturalLanguage
import Observation
import Translation
import WebKit

@Observable
final class Reading {
  struct Talk {
    let tab: WebTab
    let article: Article
    let reading: String
    var summary: Summary?
    var turns: [Asker.Turn] = []
    var asking: String?
    var answer: Answer?
    var failure: String?
    var lowered = false
    var checking: String?

    var isWorking: Bool {
      asking != nil || (summary != nil && summary?.step != .done)
    }
  }

  private(set) var article: Article?
  private(set) var language: Locale.Language?
  private(set) var talk: Talk?
  private(set) var reader: Reader?
  private(set) var translation: PageTranslation?
  private(set) var loads = 0

  @ObservationIgnored private var read: (tab: String, url: URL, name: String)?
  @ObservationIgnored private var heard: (tab: String, loading: NSKeyValueObservation)?
  @ObservationIgnored private weak var translating: WebTab?
  @ObservationIgnored private var work: Task<Void, Never>?
  @ObservationIgnored var model: () -> (any ReadingModel)? = { ReadingModels.model }
  @ObservationIgnored var offers: (Locale.Language?) async -> PageTranslation? = { await PageTranslation.offer(for: $0) }

  func watch(_ tab: WebTab?) async {
    guard let tab, let url = tab.url.map(Self.page) else {
      hear(nil)
      forget()
      return
    }
    hear(tab)
    guard !tab.isLoading else {
      forget()
      return
    }
    if let read, read.tab == tab.id {
      if read.url == url, await tab.holds(read.name) { return }
      guard !Task.isCancelled else { return }
    }
    forget()
    await take(tab, at: url)
  }

  func look(_ tab: WebTab) async {
    guard !tab.isLoading, let url = tab.url.map(Self.page), article?.hasProse != true else { return }
    guard translation?.isOn != true, talk == nil, reader == nil else { return }
    await take(tab, at: url)
  }

  private func fresh(_ tab: WebTab) async -> Bool {
    guard !tab.isLoading, let url = tab.url.map(Self.page) else { return false }
    if let read, read.tab == tab.id, read.url == url, await tab.holds(read.name) { return true }
    forget()
    await take(tab, at: url)
    return read?.tab == tab.id
  }

  private func take(_ tab: WebTab, at url: URL) async {
    let name = UUID().uuidString
    reads += 1
    let turn = reads
    let article = await tab.readArticle(as: name)
    let language = await Task.detached { article.flatMap(PageLanguage.of) }.value
    guard turn == reads, !tab.isLoading, tab.url.map(Self.page) == url, !Task.isCancelled else { return }
    guard let article, Self.isRead(article, at: url) else {
      forget()
      return
    }
    read = (tab.id, url, name)
    self.article = article
    self.language = language
    translation = nil
    let offer = await offers(language)
    if read?.name == name { translation = offer }
  }

  @ObservationIgnored private var reads = 0

  static func isRead(_ article: Article, at url: URL) -> Bool {
    article.url.map(page) == page(url)
  }

  private func forget() {
    read = nil
    article = nil
    language = nil
    reader = nil
    endTranslation()
    translation = nil
    close()
  }

  private func hear(_ tab: WebTab?) {
    guard heard?.tab != tab?.id else { return }
    heard?.loading.invalidate()
    heard = tab.map { tab in
      let loading = tab.webView.observe(\.isLoading) { [weak self] _, _ in
        MainActor.assumeIsolated { self?.loads += 1 }
      }
      return (tab.id, loading)
    }
  }

  private static func page(_ url: URL) -> URL {
    guard url.fragment() != nil, var parts = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return url }
    parts.fragment = nil
    return parts.url ?? url
  }

  var offer: SummaryOffer {
    SummaryOffer(model: ReadingModels.state, hasProse: article?.hasProse == true, readsLanguage: ReadingModels.reads(language))
  }

  func summarise(_ tab: WebTab) async {
    guard await fresh(tab), let article, article.hasProse, let name = read?.name, let model = model() else { return }
    close()
    talk = Talk(tab: tab, article: article, reading: name, summary: Summary(step: .writing))
    let summariser = Summariser(model: model, language: ReadingModels.writes(page: language))
    work = Task {
      do {
        for try await summary in summariser.summarise(article) {
          talk?.summary = summary
        }
      } catch is CancellationError {
      } catch {
        fail(error)
      }
      if let summary = talk?.summary, summary.step != .done {
        talk?.summary = summary.points.isEmpty ? nil : Summary(step: .done, points: summary.points, cutShort: summary.cutShort)
      }
    }
  }

  func ask(_ question: String) {
    let question = question.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !question.isEmpty, let talk, !talk.isWorking, let model = model() else { return }
    self.talk?.failure = nil
    self.talk?.asking = question
    self.talk?.answer = Answer()
    let asker = Asker(model: model, language: ReadingModels.writes(page: language))
    work = Task {
      do {
        for try await answer in asker.ask(question, about: talk.article, after: talk.turns) {
          self.talk?.answer = answer
        }
        if let answer = self.talk?.answer, answer.isSomething {
          self.talk?.turns.append(Asker.Turn(question: question, answer: answer))
        }
      } catch is CancellationError {
      } catch {
        fail(error)
      }
      self.talk?.asking = nil
      self.talk?.answer = nil
    }
  }

  private func fail(_ error: any Error) {
    talk?.failure = ((error as? ReadingFailure) ?? .other).sentence
  }

  func stop() {
    work?.cancel()
  }

  var working: Task<Void, Never>? { work }

  func close() {
    work?.cancel()
    work = nil
    talk = nil
  }

  func check(_ point: Point, smooth: Bool) {
    guard let talk, let block = point.block else { return }
    self.talk?.lowered = true
    self.talk?.checking = point.text
    Task {
      if await !talk.tab.show(block: block, of: talk.reading, smooth: smooth) { self.talk?.lowered = false }
    }
  }

  func raise() {
    talk?.lowered = false
  }

  struct Reader {
    let tab: WebTab
    let article: Article
    let reading: String
    var start: Int?
  }

  func openReader(_ tab: WebTab) async {
    guard await fresh(tab), let article, article.isArticle, let name = read?.name else { return }
    close()
    let start = await tab.topBlock(of: name)
    guard read?.name == name else { return }
    reader = Reader(tab: tab, article: article, reading: name, start: start)
  }

  func closeReader(at block: Int?) {
    guard let reader else { return }
    self.reader = nil
    if let block { Task { await reader.tab.show(block: block, of: reader.reading, centred: false, smooth: false) } }
  }

  func follow(_ url: URL) {
    guard let reader else { return }
    self.reader = nil
    reader.tab.follow(url)
  }

  func toggleTranslation(_ tab: WebTab) async {
    let on = translation?.isOn != true
    guard await fresh(tab), translation != nil, translation?.isOn != on else { return }
    translation?.isOn = on
    if !on { endTranslation() }
  }

  func translatable() -> [Int: String]? {
    guard let article, translation?.isOn == true else { return nil }
    return Dictionary(article.textBlocks.filter { $0.kind != .code }.map { ($0.id, $0.text) }, uniquingKeysWith: { first, _ in first })
  }

  func declineTranslation() {
    translation?.isOn = false
    endTranslation()
  }

  private func endTranslation() {
    translating?.webView.callAsyncJavaScript(TranslateScript.restore, arguments: [:], in: nil, in: ArticleScript.world)
    translating = nil
  }

  func watchBlocks(_ ids: [Int], in tab: WebTab?) async -> Bool {
    guard let tab, translation?.isOn == true, let read, read.tab == tab.id else { return false }
    translating = tab
    let watching = try? await tab.webView.callAsyncJavaScript(
      TranslateScript.start, arguments: ["ids": ids, "reading": read.name], in: nil, contentWorld: ArticleScript.world)
    return watching as? Bool == true
  }

  func blocksDue() async -> [Int] {
    guard translation?.isOn == true else { return [] }
    let ids: [Int] = await withCheckedContinuation { answer in
      guard let web = translating?.webView else { return answer.resume(returning: []) }
      web.callAsyncJavaScript(TranslateScript.next, arguments: [:], in: nil, in: ArticleScript.world) { result in
        answer.resume(returning: (try? result.get()) as? [Int] ?? [])
      }
    }
    return translation?.isOn == true ? ids : []
  }

  func put(_ text: String, in block: Int) async {
    guard translation?.isOn == true, let web = translating?.webView else { return }
    _ = try? await web.callAsyncJavaScript(
      TranslateScript.apply, arguments: ["id": block, "text": text], in: nil, contentWorld: ArticleScript.world)
  }
}

nonisolated enum PageLanguage {
  static func of(_ article: Article) -> Locale.Language? {
    let sample = String(article.textBlocks.lazy.filter { $0.kind != .code }.map(\.text).joined(separator: "\n").prefix(3000))
    guard sample.count >= 120 else { return nil }
    let recogniser = NLLanguageRecognizer()
    recogniser.processString(sample)
    guard let language = recogniser.dominantLanguage, language != .undetermined,
      (recogniser.languageHypotheses(withMaximum: 1)[language] ?? 0) >= 0.6
    else { return nil }
    return Locale.Language(identifier: language.rawValue)
  }
}
