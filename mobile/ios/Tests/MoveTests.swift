import Foundation
import IloSync
import Testing

@testable import ilo

@MainActor
@Suite struct MoveTests {
  let directory = URL.temporaryDirectory.appending(path: "move-tests-\(UUID().uuidString)")
  let blank = URL(string: "about:blank")!

  func browser(on account: any IloAccount = FixtureAccount(signedIn: true)) throws -> Browser {
    let defaults = try #require(UserDefaults(suiteName: "move-tests-\(UUID().uuidString)"))
    return Browser(
      account: PhoneAccount(account: account, directory: directory), settings: Settings(defaults: defaults),
      cache: TabCache(directory: directory.appending(path: "tabs")), favicons: Favicons(directory: directory.appending(path: "favicons")),
      downloads: testDownloads(in: directory))
  }

  func pin(in browser: Browser) throws -> SyncedNode {
    try #require(browser.account.pin(today: browser.account.openToday(url: blank, title: "Blank", in: "work").id))
  }

  @Test func `a tab is offered the account's other Spaces, never its own`() throws {
    let browser = try browser()
    #expect(browser.spacesToMove("today:1").map(\.name) == ["Home", "Reading"])
    #expect(browser.spacesToMove("today:4").map(\.name) == ["Work", "Reading"])
    #expect(browser.spacesToMove("pin-5").map(\.id) == ["work", "reading"])
    #expect(browser.spacesToMove("pin-2").map(\.id) == ["home", "reading"])
    #expect(browser.spacesToMove("folder-1").isEmpty)
    #expect(browser.spacesToMove("today:none").isEmpty)

    browser.move("today:1", to: "reading")
    #expect(browser.spacesToMove("today:1").map(\.id) == ["work", "home"])
  }

  @Test func `with one Space there's nowhere to move to`() throws {
    let account = BareAccount()
    account.phase = .ready
    account.spaces = [SyncedSpace(id: "work", name: "Work")]
    let tab = account.openToday(url: blank, title: "Only", in: "work")
    #expect(try browser(on: account).spacesToMove(tab.id).isEmpty)

    let alone = try browser(on: FixtureAccount(signedIn: false))
    let mine = alone.account.openToday(url: blank, title: "Mine", in: PhoneAccount.space.id)
    #expect(alone.spacesToMove(mine.id).isEmpty)
  }

  @Test func `a tab moved from the grid leaves the Space on screen, which stays`() throws {
    let browser = try browser()
    browser.space = "work"

    browser.move("today:2", to: "home")
    #expect(browser.space == "work")
    #expect(browser.shown == nil)
    #expect(browser.account.today(in: "work").map(\.id) == ["today:1", "today:3"])
    #expect(browser.account.today(in: "home").map(\.id) == ["today:2", "today:4"])
  }

  @Test func `the page that's up stays up, in the Space its tab moved to`() throws {
    let browser = try browser()
    let tab = browser.account.openToday(url: blank, title: "Blank", in: "work")
    browser.open(tab)
    browser.opened()
    let page = try #require(browser.page)

    browser.move(tab.id, to: "home")
    #expect(browser.pageOpen)
    #expect(browser.shown == tab.id)
    #expect(browser.page === page)
    #expect(browser.space == "home")
    #expect(browser.account.today(in: "home").first?.id == tab.id)
    browser.move("today:1", to: "reading")
    #expect(browser.space == "home")
  }

  @Test func `a moved pinned tab is shown under its new id, with the page it had loaded`() async throws {
    let browser = try browser()
    let old = try pin(in: browser)
    let typed = TypedText(url: blank, fields: [TypedText.Field(key: "note", value: "Hello", was: "")])
    browser.open(old)
    browser.opened()
    browser.cache.keep(typed, of: old.id)
    let page = try #require(browser.page)

    browser.move(old.id, to: "home")
    let new = try #require(browser.account.pinned(in: "home", folder: nil).last)
    #expect(new.id != old.id)
    #expect(browser.account.node(old.id) == nil)
    #expect(browser.shown == new.id)
    #expect(browser.page === page)
    #expect(page.id == new.id)
    #expect(page.role == .pinned(home: blank))
    #expect(browser.pageOpen)
    #expect(browser.space == "home")
    for _ in 0..<200 where await browser.cache.typed(of: new.id) == nil { try await Task.sleep(for: .milliseconds(10)) }
    #expect(await browser.cache.typed(of: new.id) == typed)
    #expect(await browser.cache.typed(of: old.id) == nil)
  }

  @Test func `a pinned tab moved from the dock keeps its page for the Space it went to`() throws {
    let browser = try browser()
    let old = try pin(in: browser)
    browser.open(old)
    browser.opened()
    let page = try #require(browser.page)
    browser.leave()
    browser.left(old.id)
    #expect(browser.shown == nil)

    browser.move(old.id, to: "reading")
    #expect(browser.space == "work")
    #expect(browser.shown == nil)
    let new = try #require(browser.account.pinned(in: "reading", folder: nil).last)
    browser.open(new)
    #expect(browser.page === page)
    #expect(browser.space == "reading")
  }

  @Test func `a pinned tab moves out of its folder, to the end of the other Space's dock`() throws {
    let browser = try browser()
    browser.move("pin-2", to: "home")
    #expect(browser.account.pinned(in: "work", folder: "folder-1").map(\.id) == ["pin-3"])
    let home = browser.dockTiles(in: "home").shown
    #expect(home.map(\.label) == ["Weather", "Peer review"])
    #expect(home.last?.id != "pin-2")
  }

  @Test func `a move the account doesn't make changes nothing`() throws {
    let account = BareAccount()
    account.phase = .ready
    account.spaces = [SyncedSpace(id: "work", name: "Work"), SyncedSpace(id: "home", name: "Home")]
    let tab = account.openToday(url: blank, title: "Stays", in: "work")
    let browser = try browser(on: account)
    browser.settings.hideTile("pin-1")
    browser.open(tab)
    browser.opened()
    let page = try #require(browser.page)

    browser.move(tab.id, to: "home")
    #expect(browser.space == "work")
    #expect(browser.shown == tab.id)
    #expect(browser.page === page)
    #expect(browser.pageOpen)
    #expect(browser.settings.hiddenTiles == ["pin-1"])
    let fixture = try self.browser()
    fixture.move("today:1", to: "nowhere")
    #expect(fixture.account.today(in: "work").map(\.id) == ["today:1", "today:2", "today:3"])
  }

  @Test func `a move neither hides a tile nor shows a hidden one`() async throws {
    let browser = try browser()
    let settings = browser.settings
    settings.hideTile("pin-1")
    settings.hideTile("folder-1")
    settings.hideTile("pin-gone")

    browser.move("pin-4", to: "home")
    browser.move("today:1", to: "home")
    #expect(settings.hiddenTiles == ["pin-1", "folder-1", "pin-gone"])
    #expect(browser.dockTiles(in: "home").shown.map(\.label) == ["Weather", "Roadmap"])

    browser.move("pin-1", to: "home")
    let moved = try #require(browser.account.pinned(in: "home", folder: nil).last)
    #expect(moved.label == "Design tokens")
    #expect(settings.hiddenTiles == [moved.id, "folder-1", "pin-gone"])
    #expect(browser.dockTiles(in: "home").shown.map(\.label) == ["Weather", "Roadmap"])
    #expect(browser.dockTiles(in: "work").shown.isEmpty)

    browser.foreground()
    for _ in 0..<300 where settings.hiddenTiles.contains("pin-gone") { try await Task.sleep(for: .milliseconds(10)) }
    #expect(settings.hiddenTiles == [moved.id, "folder-1"])
    #expect(browser.account.pinned(in: "home", folder: nil).map(\.label) == ["Weather", "Roadmap", "Design tokens"])
  }

  private func look(_ browser: Browser) async {
    browser.settings.hideTile("pin-nowhere")
    browser.foreground()
    #expect(await eventually { !browser.settings.hiddenTiles.contains("pin-nowhere") })
  }

  @Test func `a hidden pinned tab that another device moves to another Space stays hidden there`() async throws {
    let account = FixtureAccount(signedIn: true)
    let defaults = try #require(UserDefaults(suiteName: "move-tests-\(UUID().uuidString)"))
    func launch() -> Browser {
      Browser(
        account: PhoneAccount(account: account, directory: directory), settings: Settings(defaults: defaults),
        cache: TabCache(directory: directory.appending(path: "tabs")), favicons: Favicons(directory: directory.appending(path: "favicons")),
        downloads: testDownloads(in: directory))
    }
    var browser = launch()
    await look(browser)
    browser.hideTile("pin-1")
    #expect(browser.dockTiles(in: "work").shown.map(\.label) == ["Reviews", "Roadmap"])
    let before = account.spaces.map { account.allPinned(in: $0.id) }

    let moved = try #require(account.move("pin-1", to: "home"))
    #expect(moved.id != "pin-1")
    await look(browser)
    #expect(browser.settings.hiddenTiles == [moved.id])
    #expect(browser.dockTiles(in: "home").shown.map(\.label) == ["Weather"])

    let again = try #require(account.move(moved.id, to: "reading"))
    browser = launch()
    await look(browser)
    #expect(browser.settings.hiddenTiles == [again.id])
    #expect(browser.dockTiles(in: "reading").shown.allSatisfy { $0.id != again.id })

    #expect(account.allPinned(in: "work").map(\.id) == before[0].map(\.id).filter { $0 != "pin-1" })
    #expect(account.allPinned(in: "reading").last?.url == before[0].first { $0.id == "pin-1" }?.url)
  }

  @Test func `a hidden pinned tab that another device moves while the app is in front is hidden there at once`() async throws {
    let account = FixtureAccount(signedIn: true)
    let browser = try browser(on: account)
    await look(browser)
    browser.hideTile("pin-1")
    #expect(browser.dockTiles(in: "work").shown.map(\.label) == ["Reviews", "Roadmap"])
    let home = browser.dockTiles(in: "home").shown.map(\.label)

    let moved = try #require(account.move("pin-1", to: "home"))
    #expect(await eventually(seconds: 10) { browser.settings.hiddenTiles == [moved.id] })
    #expect(browser.dockTiles(in: "home").shown.map(\.label) == home)
    #expect(account.allPinned(in: "home").map(\.id).contains(moved.id))
  }

  @Test func `a move that reaches the phone in two halves keeps the tile hidden, and what's gone is forgotten at the front`() async throws {
    let account = FixtureAccount(signedIn: true)
    let browser = try browser(on: account)
    await look(browser)
    browser.hideTile("pin-1")

    let loose = try #require(account.unpin("pin-1"))
    for _ in 0..<20 { await Task.yield() }
    #expect(browser.settings.hiddenTiles == ["pin-1"])
    let again = try #require(account.pin(today: loose.id))
    #expect(await eventually(seconds: 10) { browser.settings.hiddenTiles == [again.id] })

    account.unpin(again.id)
    for _ in 0..<20 { await Task.yield() }
    #expect(browser.settings.hiddenTiles == [again.id])
    await look(browser)
    #expect(browser.settings.hiddenTiles.isEmpty)
  }

  @Test func `a pinned tab that's new elsewhere is shown, whatever was hidden and is gone`() async throws {
    let account = FixtureAccount(signedIn: true)
    let browser = try browser(on: account)
    await look(browser)
    let page = try #require(account.node("pin-1")?.url)
    let twin = try #require(account.pin(today: account.openToday(url: page, title: "Twin", in: "home").id))
    await look(browser)
    browser.hideTile("pin-1")

    account.unpin("pin-1")
    let other = try #require(account.pin(today: account.openToday(url: blank, title: "Other", in: "home").id))
    await look(browser)
    #expect(browser.settings.hiddenTiles.isEmpty)
    #expect(browser.dockTiles(in: "home").shown.map(\.id).contains(twin.id))
    #expect(browser.dockTiles(in: "home").shown.map(\.id).contains(other.id))
  }
}
