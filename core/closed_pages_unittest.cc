#include "browser_core/closed_pages.h"

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/files/file_path.h"
#include "base/strings/string_number_conversions.h"
#include "base/test/task_environment.h"
#include "components/sessions/core/serialized_navigation_entry.h"
#include "components/sessions/core/tab_restore_service_client.h"
#include "components/sessions/core/tab_restore_service_helper.h"
#include "components/sessions/core/tab_restore_types.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core {
namespace {

using sessions::tab_restore::Tab;
using sessions::tab_restore::Type;
using sessions::tab_restore::Window;

class FakeClient : public sessions::TabRestoreServiceClient {
 public:
  sessions::LiveTabContext* CreateLiveTabContext(
      sessions::LiveTabContext*,
      sessions::SessionWindow::WindowType,
      const std::string&,
      const gfx::Rect&,
      ui::mojom::WindowShowState,
      const std::string&,
      const std::string&,
      const std::map<std::string, std::string>&) override {
    return nullptr;
  }
  sessions::LiveTabContext* FindLiveTabContextForTab(const sessions::LiveTab*) override {
    return nullptr;
  }
  sessions::LiveTabContext* FindLiveTabContextWithID(SessionID) override { return nullptr; }
  sessions::LiveTabContext* FindLiveTabContextWithGroup(tab_groups::TabGroupId) override {
    return nullptr;
  }
  bool ShouldTrackURLForRestore(const GURL&) override { return true; }
  std::string GetExtensionAppIDForTab(sessions::LiveTab*) override { return std::string(); }
  base::FilePath GetPathToSaveTo() override { return base::FilePath(); }
  GURL GetNewTabURL() override { return GURL("chrome://newtab/"); }
  bool HasLastSession() override { return false; }
  void GetLastSession(sessions::GetLastSessionCallback) override {}
};

class FakeService : public sessions::TabRestoreService {
 public:
  FakeService() : helper_(this, &client_, nullptr) {}

  void Add(std::unique_ptr<sessions::tab_restore::Entry> entry) {
    ASSERT_TRUE(helper_.AddEntry(std::move(entry), true, true));
  }
  int deletions() const { return deletions_; }

  void AddObserver(sessions::TabRestoreServiceObserver* observer) override {
    helper_.AddObserver(observer);
  }
  void RemoveObserver(sessions::TabRestoreServiceObserver* observer) override {
    helper_.RemoveObserver(observer);
  }
  std::optional<SessionID> CreateHistoricalTab(sessions::LiveTab*, int) override {
    return std::nullopt;
  }
  std::optional<SessionID> CreateHistoricalGroup(sessions::LiveTabContext*,
                                                 const tab_groups::TabGroupId&) override {
    return std::nullopt;
  }
  void CreateHistoricalSplit(sessions::LiveTabContext*, const split_tabs::SplitTabId&) override {}
  void GroupClosed(const tab_groups::TabGroupId&) override {}
  void GroupCloseStopped(const tab_groups::TabGroupId&) override {}
  void SplitClosed(const split_tabs::SplitTabId&) override {}
  void SplitCloseStopped(const split_tabs::SplitTabId&) override {}
  std::optional<SessionID> BrowserClosing(sessions::LiveTabContext*) override {
    return std::nullopt;
  }
  void BrowserClosed(sessions::LiveTabContext*) override {}
  void ClearEntries() override { helper_.ClearEntries(); }
  void DeleteNavigationEntries(const DeletionPredicate& predicate) override {
    ++deletions_;
    helper_.DeleteNavigationEntries(predicate);
  }
  const Entries& entries() const override { return helper_.entries(); }
  std::vector<sessions::LiveTab*> RestoreMostRecentEntry(sessions::LiveTabContext*) override {
    return {};
  }
  void RemoveEntryById(SessionID) override {}
  void RemoveLeastRecentlyUsedEntries(int) override {}
  std::optional<std::vector<sessions::LiveTab*>> RestoreEntryById(sessions::LiveTabContext*,
                                                                  SessionID,
                                                                  WindowOpenDisposition) override {
    return std::nullopt;
  }
  void LoadTabsFromLastSession() override {}
  bool IsLoaded() const override { return true; }
  void DeleteLastSession() override {}
  bool IsRestoring() const override { return false; }

 private:
  FakeClient client_;
  sessions::TabRestoreServiceHelper helper_;
  int deletions_ = 0;
};

std::unique_ptr<Tab> ClosedTab(const std::vector<int>& navigations) {
  auto tab = std::make_unique<Tab>();
  for (int id : navigations) {
    sessions::SerializedNavigationEntry navigation;
    navigation.set_index(static_cast<int>(tab->navigations.size()));
    navigation.set_unique_id(id);
    navigation.set_virtual_url(GURL("https://example.com/" + base::NumberToString(id)));
    tab->navigations.push_back(std::move(navigation));
  }
  tab->current_navigation_index = static_cast<int>(tab->navigations.size()) - 1;
  return tab;
}

std::unique_ptr<Window> ClosedWindow(std::vector<std::unique_ptr<Tab>> tabs) {
  auto window = std::make_unique<Window>();
  window->tabs = std::move(tabs);
  window->selected_tab_index = 0;
  return window;
}

std::vector<int> Navigations(const Tab& tab) {
  std::vector<int> ids;
  for (const sessions::SerializedNavigationEntry& navigation : tab.navigations) {
    ids.push_back(navigation.unique_id());
  }
  return ids;
}

class ClosedPagesTest : public testing::Test {
 protected:
  base::test::TaskEnvironment task_environment_;
  FakeService service_;
};

TEST_F(ClosedPagesTest, ATabMadeOnlyOfPagesThatKeptNothingIsTakenOutAsItIsRecorded) {
  ClosedPages closed(&service_);
  service_.Add(ClosedTab({1, 2}));
  closed.Forget({11, 12});
  EXPECT_EQ(service_.deletions(), 0) << "an entry holding none of them is left as it is";

  service_.Add(ClosedTab({11, 12}));
  ASSERT_EQ(service_.entries().size(), 1u);
  const auto& kept = *service_.entries().front();
  ASSERT_EQ(kept.type, Type::TAB);
  EXPECT_EQ(Navigations(static_cast<const Tab&>(kept)), (std::vector<int>{1, 2}));
  EXPECT_EQ(service_.deletions(), 1);
}

TEST_F(ClosedPagesTest, AWindowWithOneTabThatKeptNothingKeepsItsOtherTabs) {
  ClosedPages closed(&service_);
  std::vector<std::unique_ptr<Tab>> tabs;
  tabs.push_back(ClosedTab({1, 21}));
  tabs.push_back(ClosedTab({2, 3}));
  tabs.push_back(ClosedTab({4}));
  service_.Add(ClosedWindow(std::move(tabs)));
  closed.Forget({1, 21});

  ASSERT_EQ(service_.entries().size(), 1u);
  const auto& kept = *service_.entries().front();
  ASSERT_EQ(kept.type, Type::WINDOW);
  const Window& window = static_cast<const Window&>(kept);
  ASSERT_EQ(window.tabs.size(), 2u);
  EXPECT_EQ(Navigations(*window.tabs[0]), (std::vector<int>{2, 3}));
  EXPECT_EQ(Navigations(*window.tabs[1]), (std::vector<int>{4}));
}

TEST_F(ClosedPagesTest, AWindowLeftWithOneTabIsKeptAsThatTabAsChromiumKeepsIt) {
  ClosedPages closed(&service_);
  closed.Forget({31});
  std::vector<std::unique_ptr<Tab>> tabs;
  tabs.push_back(ClosedTab({31}));
  tabs.push_back(ClosedTab({5, 6}));
  service_.Add(ClosedWindow(std::move(tabs)));

  ASSERT_EQ(service_.entries().size(), 1u);
  const auto& kept = *service_.entries().front();
  ASSERT_EQ(kept.type, Type::TAB);
  EXPECT_EQ(Navigations(static_cast<const Tab&>(kept)), (std::vector<int>{5, 6}));
}

TEST_F(ClosedPagesTest, AnEntryReadBackFromTheDiskIsNeverTakenForOne) {
  ClosedPages closed(&service_);
  closed.Forget({0, 41});
  service_.Add(ClosedTab({0, 0}));
  ASSERT_EQ(service_.entries().size(), 1u);
  EXPECT_EQ(service_.deletions(), 0);
}

}
}
