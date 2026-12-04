#include "browser_core/handed_back.h"

#include <algorithm>
#include <cstdint>
#include <iterator>
#include <map>
#include <optional>
#include <ostream>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "base/test/task_environment.h"
#include "browser_core/space.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core::handed_back {
namespace {

using Rows = std::vector<bc_id>;

struct Left {
  Space::Node node;
  Rows split;
  std::optional<Pin> pin;
  bc_id today_folder = 0;
};

class HandedBackTest : public testing::Test {
 protected:
  void SetUp() override {
    work_ = Space::Create("Work");
    work_->AddPinned(1, 0, 0, Url(1));
    docs_ = work_->AddFolder("Docs", 0, 1);
    work_->AddPinned(2, docs_, 0, Url(2));
    notes_ = work_->AddFolder("Notes", docs_, 1);
    work_->AddPinned(3, notes_, 0, Url(3));
    work_->AddPinned(4, notes_, 1, Url(4));
    ASSERT_TRUE(work_->Split(4, 3, GURL()));
    work_->AddPinned(5, docs_, 2, Url(5));
    work_->AddPinned(6, 0, 2, Url(6));
    for (bc_id tab : {11, 12, 13}) {
      work_->AddAt(tab, SIZE_MAX);
    }
    ASSERT_TRUE(work_->Split(13, 12, GURL()));
    ASSERT_EQ(work_->pinned_rows(), (Rows{1, docs_, 2, notes_, 3, 4, 5, 6}));
    ASSERT_EQ(work_->today(), (Rows{11, 12, 13}));
  }

  void TearDown() override { Space::Delete(work_->id()); }

  Left Give(bc_id tab) {
    Left left{.node = *work_->NodeOf(tab),
              .split = work_->Panes(tab),
              .pin = PinOf(*work_, tab),
              .today_folder = TodayFolderOf(*work_, tab)};
    std::map<bc_id, Rows> handed;
    for (const auto& [given, earlier] : handed_) {
      handed[given] = earlier.split;
    }
    left.split = SplitWith(std::move(left.split), tab, handed);
    if (left.split.size() < 2) {
      left.split.clear();
    }
    work_->Remove(tab);
    handed_[tab] = left;
    return left;
  }

  void Return(bc_id tab, const Left& left) {
    handed_.erase(tab);
    work_->AddAt(tab, 0);
    Put(*work_, tab, left.node, left.split, left.pin, left.today_folder);
  }

  bc_id AddTrip() {
    for (bc_id tab : {21, 22, 23, 24}) {
      work_->AddAt(tab, SIZE_MAX);
    }
    const bc_id trip = work_->AddTodayFolder("Trip", {21, 22, 23});
    EXPECT_TRUE(trip);
    EXPECT_EQ(work_->today(), (Rows{11, 12, 13, 21, 22, 23, 24}));
    return trip;
  }

  Today SavedToday(bc_id tab, const Left& left) const {
    return TodayWith(
        *work_,
        {{.tab = tab, .node = left.node, .folder = left.today_folder, .split = left.split}});
  }

  Rows RunOf(const Today& saved, bc_id folder) const {
    Rows in;
    std::vector<size_t> at;
    for (size_t i = 0; i < saved.rows.size(); ++i) {
      auto handed = saved.folders.find(saved.rows[i]);
      if ((handed == saved.folders.end() ? TodayFolderOf(*work_, saved.rows[i]) : handed->second) ==
          folder) {
        in.push_back(saved.rows[i]);
        at.push_back(i);
      }
    }
    EXPECT_TRUE(at.empty() || at.back() - at.front() + 1 == at.size());
    return in;
  }

  bool HasNode(bc_id tab, const Left& left) const {
    const Space::Node* node = work_->NodeOf(tab);
    return node && node->id == left.node.id && node->position.Equals(left.node.position);
  }

  std::map<bc_id, std::string> Nodes() const {
    std::map<bc_id, std::string> nodes;
    const Rows today_folders = work_->TodayFolders();
    for (const Rows* rows : {&work_->pinned_rows(), &work_->today(), &today_folders}) {
      for (bc_id row : *rows) {
        const Space::Node* node = work_->NodeOf(row);
        nodes[row] = node ? node->id.AsLowercaseString() + " " + node->position.ToDebugString()
                          : std::string();
      }
    }
    return nodes;
  }

  Pinned SavedWith(bc_id tab, const Left& left) const {
    return PinnedWith(*work_,
                      {{.tab = tab, .node = left.node, .pin = *left.pin, .split = left.split}});
  }

  size_t RowOf(bc_id row) const {
    return std::ranges::find(work_->pinned_rows(), row) - work_->pinned_rows().begin();
  }

  static GURL Url(bc_id tab) { return GURL("https://example.com/" + std::to_string(tab)); }

  base::test::TaskEnvironment task_environment_;
  Space* work_ = nullptr;
  std::map<bc_id, Left> handed_;
  bc_id docs_ = 0;
  bc_id notes_ = 0;
};

TEST_F(HandedBackTest, OnlyAPinnedTabHasAPin) {
  EXPECT_FALSE(PinOf(*work_, 11));
  EXPECT_FALSE(PinOf(*work_, docs_));
  const std::optional<Pin> pin = PinOf(*work_, 3);
  ASSERT_TRUE(pin);
  EXPECT_EQ(pin->url, Url(3));
  ASSERT_EQ(pin->folders.size(), 2u);
  EXPECT_EQ(pin->folders[0].id, notes_);
  EXPECT_EQ(pin->folders[1].id, docs_);
  EXPECT_TRUE(PinOf(*work_, 1)->folders.empty());
}

TEST_F(HandedBackTest, APinnedTabComesBackPinnedWhereItWas) {
  for (bc_id tab : {1, 2, 5, 6}) {
    const Left left = Give(tab);
    EXPECT_FALSE(work_->Has(tab));
    Return(tab, left);
    EXPECT_EQ(work_->pinned_rows(), (Rows{1, docs_, 2, notes_, 3, 4, 5, 6})) << tab;
    EXPECT_EQ(work_->today(), (Rows{11, 12, 13})) << tab;
    EXPECT_EQ(work_->PinnedUrl(tab), Url(tab));
    EXPECT_TRUE(HasNode(tab, left)) << tab;
  }
  EXPECT_EQ(work_->FolderOf(2), docs_);
  EXPECT_EQ(work_->FolderOf(6), 0u);
}

TEST_F(HandedBackTest, APinnedTabComesBackBetweenTheRowsItWasBetween) {
  const Left left = Give(5);
  work_->AddPinned(7, docs_, 0, Url(7));
  work_->Remove(2);
  Return(5, left);
  EXPECT_EQ(work_->pinned_rows(), (Rows{1, docs_, 7, notes_, 3, 4, 5, 6}));
  EXPECT_EQ(work_->PinnedUrl(5), Url(5));
  EXPECT_TRUE(HasNode(5, left));
}

TEST_F(HandedBackTest, APinnedTabOfASplitViewRejoinsItWithItsNodeAndItsAddress) {
  for (bc_id tab : {3, 4}) {
    const Left left = Give(tab);
    EXPECT_EQ(work_->Panes(tab == 3 ? 4 : 3).size(), 1u);
    Return(tab, left);
    EXPECT_EQ(work_->pinned_rows(), (Rows{1, docs_, 2, notes_, 3, 4, 5, 6})) << tab;
    EXPECT_EQ(work_->Panes(tab), (Rows{3, 4})) << tab;
    EXPECT_EQ(work_->FolderOf(tab), notes_);
    EXPECT_EQ(work_->PinnedUrl(tab), Url(tab));
    EXPECT_TRUE(HasNode(tab, left)) << tab;
  }
}

TEST_F(HandedBackTest, APinnedTabStaysLooseOnceItsSplitsOtherTabIsUnpinned) {
  const Left left = Give(4);
  work_->Unpin(3);
  Return(4, left);
  EXPECT_EQ(work_->pinned_rows(), (Rows{1, docs_, 2, notes_, 4, 5, 6}));
  EXPECT_EQ(work_->Panes(4), Rows{4});
  EXPECT_EQ(work_->PinnedUrl(4), Url(4));
}

TEST_F(HandedBackTest, OnceItsFolderIsGoneItsInTheOneThatHeldItWhereTheFolderWas) {
  const Left left = Give(3);
  work_->DeleteFolder(notes_);
  ASSERT_EQ(work_->pinned_rows(), (Rows{1, docs_, 2, 4, 5, 6}));
  Return(3, left);
  EXPECT_EQ(work_->FolderOf(3), docs_);
  EXPECT_EQ(work_->pinned_rows(), (Rows{1, docs_, 2, 3, 4, 5, 6}));
  EXPECT_EQ(work_->Panes(3), (Rows{3, 4}));
  EXPECT_EQ(work_->PinnedUrl(3), Url(3));
  EXPECT_EQ(work_->NodeOf(3)->id, left.node.id);
}

TEST_F(HandedBackTest, OutsideEveryFolderOnceAllItWasInAreGone) {
  const Left left = Give(2);
  work_->DeleteFolder(docs_);
  Return(2, left);
  EXPECT_TRUE(work_->IsPinned(2));
  EXPECT_EQ(work_->FolderOf(2), 0u);
  EXPECT_LT(RowOf(1), RowOf(2));
  EXPECT_LT(RowOf(2), RowOf(6));
  EXPECT_EQ(work_->PinnedUrl(2), Url(2));
  EXPECT_EQ(work_->NodeOf(2)->id, left.node.id);
}

TEST_F(HandedBackTest, NoRowsNodeChangesWithAGiveAndAReturn) {
  const std::map<bc_id, std::string> before = Nodes();
  for (bc_id tab : {1, 2, 3, 4, 5, 6, 11, 12, 13}) {
    const Left left = Give(tab);
    Return(tab, left);
    EXPECT_EQ(Nodes(), before) << tab;
  }
}

TEST_F(HandedBackTest, AHandedPinIsSavedWhereItComesBack) {
  for (bc_id tab : {1, 2, 3, 4, 5, 6}) {
    const bc_id folder = work_->FolderOf(tab);
    const Left left = Give(tab);
    const Pinned saved = SavedWith(tab, left);
    EXPECT_EQ(saved.rows, (Rows{1, docs_, 2, notes_, 3, 4, 5, 6})) << tab;
    EXPECT_EQ(saved.folders, (std::map<bc_id, bc_id>{{tab, folder}})) << tab;
    Return(tab, left);
    EXPECT_EQ(work_->pinned_rows(), saved.rows) << tab;
  }
}

TEST_F(HandedBackTest, HandedPinsOfOneFolderAreSavedInTheirOrder) {
  const Left two = Give(2);
  const Left five = Give(5);
  ASSERT_EQ(work_->pinned_rows(), (Rows{1, docs_, notes_, 3, 4, 6}));
  for (const std::vector<Held>& held :
       {std::vector<Held>{{.tab = 2, .node = two.node, .pin = *two.pin},
                          {.tab = 5, .node = five.node, .pin = *five.pin}},
        std::vector<Held>{{.tab = 5, .node = five.node, .pin = *five.pin},
                          {.tab = 2, .node = two.node, .pin = *two.pin}}}) {
    const Pinned saved = PinnedWith(*work_, held);
    EXPECT_EQ(saved.rows, (Rows{1, docs_, 2, notes_, 3, 4, 5, 6}));
    EXPECT_EQ(saved.folders, (std::map<bc_id, bc_id>{{2, docs_}, {5, docs_}}));
  }
}

TEST_F(HandedBackTest, AHandedPinWhoseFolderIsGoneIsSavedInTheOneThatHeldIt) {
  const Left left = Give(5);
  work_->DeleteFolder(docs_);
  const Pinned saved = SavedWith(5, left);
  EXPECT_EQ(saved.folders, (std::map<bc_id, bc_id>{{5, 0}}));
  Return(5, left);
  EXPECT_EQ(work_->pinned_rows(), saved.rows);
  EXPECT_EQ(work_->FolderOf(5), 0u);
}

TEST_F(HandedBackTest, ATodayTabComesBackWhereItWasAndIntoItsSplit) {
  Left left = Give(11);
  EXPECT_FALSE(left.pin);
  Return(11, left);
  EXPECT_EQ(work_->today(), (Rows{11, 12, 13}));
  EXPECT_TRUE(HasNode(11, left));
  for (bc_id tab : {12, 13}) {
    left = Give(tab);
    Return(tab, left);
    EXPECT_EQ(work_->today(), (Rows{11, 12, 13})) << tab;
    EXPECT_EQ(work_->Panes(tab), (Rows{12, 13})) << tab;
    EXPECT_FALSE(work_->IsPinned(tab));
    EXPECT_TRUE(HasNode(tab, left)) << tab;
  }
}

TEST_F(HandedBackTest, ATodayTabStaysLooseOnceItsSplitsOtherTabIsPinned) {
  const Left left = Give(13);
  work_->Pin(12, [](bc_id tab) { return Url(tab); });
  Return(13, left);
  EXPECT_EQ(work_->today(), (Rows{11, 13}));
  EXPECT_EQ(work_->Panes(13), Rows{13});
}

TEST_F(HandedBackTest, OnlyATodayTabInATodaysFolderHasOne) {
  const bc_id trip = AddTrip();
  EXPECT_EQ(TodayFolderOf(*work_, 22), trip);
  EXPECT_EQ(TodayFolderOf(*work_, 24), 0u);
  EXPECT_EQ(TodayFolderOf(*work_, 2), 0u);
}

TEST_F(HandedBackTest, ATodayTabComesBackIntoItsTodaysFolderFromBetweenItsTabs) {
  const bc_id trip = AddTrip();
  const Left left = Give(22);
  EXPECT_EQ(work_->TodayFolderTabs(trip), (Rows{21, 23}));
  Return(22, left);
  EXPECT_EQ(work_->today(), (Rows{11, 12, 13, 21, 22, 23, 24}));
  EXPECT_EQ(work_->TodayFolderTabs(trip), (Rows{21, 22, 23}));
  EXPECT_TRUE(HasNode(22, left));
}

TEST_F(HandedBackTest, ATodaysFoldersFirstTabAndItsLastComeBackIntoIt) {
  const bc_id trip = AddTrip();
  for (bc_id tab : {21, 23}) {
    const Left left = Give(tab);
    Return(tab, left);
    EXPECT_EQ(work_->today(), (Rows{11, 12, 13, 21, 22, 23, 24})) << tab;
    EXPECT_EQ(work_->TodayFolderTabs(trip), (Rows{21, 22, 23})) << tab;
    EXPECT_TRUE(HasNode(tab, left)) << tab;
  }
}

TEST_F(HandedBackTest, OnceItsTodaysFolderIsDeletedItsLooseAtItsPlace) {
  const bc_id trip = AddTrip();
  const Left left = Give(22);
  work_->DeleteFolder(trip);
  Return(22, left);
  EXPECT_EQ(work_->today(), (Rows{11, 12, 13, 21, 22, 23, 24}));
  EXPECT_TRUE(work_->TodayFolders().empty());
  EXPECT_EQ(work_->FolderOf(22), 0u);
  EXPECT_TRUE(HasNode(22, left));
}

TEST_F(HandedBackTest, OnceItsTodaysFolderWentWithItsLastTabItsLooseAtItsPlace) {
  const bc_id trip = AddTrip();
  std::map<bc_id, Left> left;
  for (bc_id tab : {21, 22, 23}) {
    left[tab] = Give(tab);
  }
  EXPECT_FALSE(work_->IsTodayFolder(trip));
  for (bc_id tab : {22, 21, 23}) {
    Return(tab, left[tab]);
    EXPECT_TRUE(work_->TodayFolders().empty()) << tab;
  }
  EXPECT_EQ(work_->today(), (Rows{11, 12, 13, 21, 22, 23, 24}));
}

TEST_F(HandedBackTest, NoTodaysFoldersNodeChangesWithAGiveAndAReturn) {
  AddTrip();
  for (bc_id tab : {31, 32}) {
    work_->AddAt(tab, SIZE_MAX);
  }
  ASSERT_TRUE(work_->AddTodayFolder("Plans", {31, 32}));
  const std::map<bc_id, std::string> before = Nodes();
  for (bc_id tab : {21, 22, 23, 24, 31, 32}) {
    const Left left = Give(tab);
    Return(tab, left);
    EXPECT_EQ(Nodes(), before) << tab;
  }
}

TEST_F(HandedBackTest, AHandedTodayTabIsSavedInItsTodaysFolderWhereItComesBack) {
  const bc_id trip = AddTrip();
  for (bc_id tab : {21, 22, 23}) {
    const Left left = Give(tab);
    const Today saved = SavedToday(tab, left);
    EXPECT_EQ(saved.rows, (Rows{11, 12, 13, 21, 22, 23, 24})) << tab;
    EXPECT_EQ(RunOf(saved, trip), (Rows{21, 22, 23})) << tab;
    Return(tab, left);
  }
  const Left left = Give(24);
  const Today saved = SavedToday(24, left);
  EXPECT_EQ(saved.rows, (Rows{11, 12, 13, 21, 22, 23, 24}));
  EXPECT_TRUE(saved.folders.empty());
}

TEST_F(HandedBackTest, HandedTodayTabsOfOneTodaysFolderAreSavedInItInTheirOrder) {
  const bc_id trip = AddTrip();
  const Left first = Give(21), second = Give(22);
  const Today saved =
      TodayWith(*work_, {{.tab = 22, .node = second.node, .folder = second.today_folder},
                         {.tab = 21, .node = first.node, .folder = first.today_folder}});
  EXPECT_EQ(saved.rows, (Rows{11, 12, 13, 21, 22, 23, 24}));
  EXPECT_EQ(RunOf(saved, trip), (Rows{21, 22, 23}));
}

TEST_F(HandedBackTest, AHandedTodayTabIsSavedWithItsTodaysFolderWhereverThatIsNow) {
  const bc_id trip = AddTrip();
  const Left left = Give(22);
  work_->MoveFolder(trip, false, 0, 0, &Url);
  ASSERT_EQ(work_->today(), (Rows{21, 23, 11, 12, 13, 24}));
  const Today saved = SavedToday(22, left);
  EXPECT_EQ(RunOf(saved, trip).size(), 3u);
  EXPECT_EQ(saved.folders.at(22), trip);
  Return(22, left);
  EXPECT_EQ(work_->today(), saved.rows);
  EXPECT_EQ(work_->TodayFolderTabs(trip).size(), 3u);
}

TEST_F(HandedBackTest, AHandedTodayTabWhoseTodaysFolderIsGoneIsSavedLoose) {
  const bc_id trip = AddTrip();
  const Left left = Give(22);
  work_->DeleteFolder(trip);
  const Today saved = SavedToday(22, left);
  EXPECT_EQ(saved.rows, (Rows{11, 12, 13, 21, 22, 23, 24}));
  EXPECT_TRUE(saved.folders.empty());
}

TEST_F(HandedBackTest, ATodayTabComesBackIntoATodaysFolderMadeAroundItsPlaceMeanwhile) {
  for (bc_id tab : {21, 22, 23}) {
    work_->AddAt(tab, SIZE_MAX);
  }
  const Left left = Give(22);
  EXPECT_EQ(left.today_folder, 0u);
  const bc_id trip = work_->AddTodayFolder("Trip", {21, 23});
  ASSERT_TRUE(trip);
  Return(22, left);
  EXPECT_EQ(work_->today(), (Rows{11, 12, 13, 21, 22, 23}));
  EXPECT_EQ(work_->TodayFolderTabs(trip), (Rows{21, 22, 23}));
  EXPECT_EQ(work_->TodayFolders(), Rows{trip});
  EXPECT_TRUE(HasNode(22, left));
}

TEST_F(HandedBackTest, ATodayTabIsSavedInATodaysFolderMadeAroundItsPlaceMeanwhile) {
  for (bc_id tab : {21, 22, 23}) {
    work_->AddAt(tab, SIZE_MAX);
  }
  const Left left = Give(22);
  const bc_id trip = work_->AddTodayFolder("Trip", {21, 23});
  ASSERT_TRUE(trip);
  const Today saved = SavedToday(22, left);
  EXPECT_EQ(saved.rows, (Rows{11, 12, 13, 21, 22, 23}));
  EXPECT_EQ(RunOf(saved, trip), (Rows{21, 22, 23}));
  EXPECT_EQ(saved.folders.at(22), trip);
  const Left beside = Give(13);
  EXPECT_TRUE(SavedToday(13, beside).folders.empty());
}

TEST_F(HandedBackTest, AHandedPinsPlaceIsWhereItComesBack) {
  const Left left = Give(5);
  const Pinned saved = SavedWith(5, left);
  const std::optional<Place> place = PlaceOf(saved.rows, saved.folders, 5);
  ASSERT_TRUE(place);
  Return(5, left);
  EXPECT_EQ(place->index, RowOf(5));
  EXPECT_EQ(place->folder, work_->FolderOf(5));
  EXPECT_EQ(place->folder, docs_);
}

TEST_F(HandedBackTest, AHandedPinWhoseFolderIsGoneHasItsPlaceOutsideIt) {
  const Left left = Give(5);
  work_->DeleteFolder(docs_);
  const Pinned saved = SavedWith(5, left);
  const std::optional<Place> place = PlaceOf(saved.rows, saved.folders, 5);
  ASSERT_TRUE(place);
  EXPECT_EQ(place->folder, 0u);
  Return(5, left);
  EXPECT_EQ(place->index, RowOf(5));
}

TEST_F(HandedBackTest, TwoHandedPinsOfOneFolderHaveTheirPlacesInOrder) {
  const Left two = Give(2);
  const Left five = Give(5);
  const Pinned saved = PinnedWith(*work_, {{.tab = 5, .node = five.node, .pin = *five.pin},
                                           {.tab = 2, .node = two.node, .pin = *two.pin}});
  const std::optional<Place> upper = PlaceOf(saved.rows, saved.folders, 2);
  const std::optional<Place> lower = PlaceOf(saved.rows, saved.folders, 5);
  ASSERT_TRUE(upper && lower);
  Return(2, two);
  Return(5, five);
  EXPECT_EQ(upper->index, RowOf(2));
  EXPECT_EQ(lower->index, RowOf(5));
  EXPECT_EQ(upper->folder, docs_);
  EXPECT_EQ(lower->folder, docs_);
}

TEST_F(HandedBackTest, AHandedTodayTabsPlaceIsWhereItComesBackInItsTodaysFolder) {
  const bc_id trip = AddTrip();
  const Left left = Give(22);
  const Today saved = SavedToday(22, left);
  const std::optional<Place> place = PlaceOf(saved.rows, saved.folders, 22);
  ASSERT_TRUE(place);
  Return(22, left);
  const Rows& today = work_->today();
  EXPECT_EQ(place->index, static_cast<size_t>(std::ranges::find(today, 22) - today.begin()));
  EXPECT_EQ(place->folder, trip);
  EXPECT_EQ(TodayFolderOf(*work_, 22), trip);
}

TEST_F(HandedBackTest, ATodayTabInNoFolderHasItsPlaceInNone) {
  const Left left = Give(11);
  const Today saved = SavedToday(11, left);
  const std::optional<Place> place = PlaceOf(saved.rows, saved.folders, 11);
  ASSERT_TRUE(place);
  EXPECT_EQ(place->folder, 0u);
  Return(11, left);
  const Rows& today = work_->today();
  EXPECT_EQ(place->index, static_cast<size_t>(std::ranges::find(today, 11) - today.begin()));
}

TEST_F(HandedBackTest, ATabThatIsNotAmongTheRowsHasNoPlace) {
  const Left left = Give(5);
  const Pinned saved = SavedWith(5, left);
  EXPECT_FALSE(PlaceOf(saved.rows, saved.folders, 11));
  EXPECT_FALSE(PlaceOf(saved.rows, saved.folders, 99));
}

TEST_F(HandedBackTest, AMiddlePaneComesBackAndIsSavedBetweenItsPanes) {
  ASSERT_TRUE(work_->Split(11, 12, GURL(), true));
  ASSERT_EQ(work_->Panes(12), (Rows{11, 12, 13}));
  const Left today = Give(12);
  const Today saved_today = SavedToday(12, today);
  EXPECT_EQ(saved_today.rows, (Rows{11, 12, 13}));
  EXPECT_EQ(PlaceOf(saved_today.rows, saved_today.folders, 12)->index, 1u);
  Return(12, today);
  EXPECT_EQ(work_->today(), saved_today.rows);
  EXPECT_EQ(work_->Panes(12), (Rows{11, 12, 13}));

  work_->AddPinned(7, notes_, 2, Url(7));
  ASSERT_TRUE(work_->Split(7, 4, Url(7)));
  ASSERT_EQ(work_->Panes(4), (Rows{3, 4, 7}));
  const Rows pinned = work_->pinned_rows();
  const Left pin = Give(4);
  const Pinned saved_pinned = SavedWith(4, pin);
  EXPECT_EQ(saved_pinned.rows, pinned);
  EXPECT_EQ(saved_pinned.folders, (std::map<bc_id, bc_id>{{4, notes_}}));
  Return(4, pin);
  EXPECT_EQ(work_->pinned_rows(), pinned);
  EXPECT_EQ(work_->Panes(4), (Rows{3, 4, 7}));
}

TEST_F(HandedBackTest, APaneJoiningItsSplitInAnotherFolderIsSavedInThatFolder) {
  const Left left = Give(3);
  work_->AddPinned(7, 0, 0, Url(7));
  ASSERT_TRUE(work_->Split(4, 7, Url(4)));
  ASSERT_EQ(work_->Panes(7), (Rows{7, 4}));
  const Pinned saved = SavedWith(3, left);
  Return(3, left);
  EXPECT_EQ(work_->pinned_rows(), saved.rows);
  EXPECT_EQ(saved.folders.at(3), work_->FolderOf(3));
  EXPECT_EQ(work_->FolderOf(3), 0u);
  EXPECT_EQ(work_->Panes(3), (Rows{3, 7, 4}));
}

TEST_F(HandedBackTest, ASplitLeavesWithThePanesHandedBeforeIt) {
  EXPECT_EQ(SplitWith({13}, 13, {{12, {12, 13}}}), (Rows{12, 13}));
  EXPECT_EQ(SplitWith({13, 14}, 13, {{12, {12, 13}}}), (Rows{12, 13, 14}));
  EXPECT_EQ(SplitWith({12}, 12, {{11, {11, 12, 13}}}), (Rows{11, 12}));
  EXPECT_EQ(SplitWith({12}, 12, {{11, {11, 12, 13}}, {13, {11, 12, 13}}}), (Rows{11, 12, 13}));
  EXPECT_EQ(SplitWith({12}, 12, {{13, {11, 13, 12}}, {11, {11, 13, 12}}}), (Rows{11, 13, 12}));
  EXPECT_EQ(SplitWith({12, 13}, 12, {{11, {11, 12, 13}}}), (Rows{11, 12, 13}));
  EXPECT_EQ(SplitWith({11, 12}, 11, {{13, {11, 12, 13}}}), (Rows{11, 12, 13}));
  EXPECT_EQ(SplitWith({14, 12}, 12, {{11, {11, 12}}}), (Rows{14, 11, 12}));
  EXPECT_EQ(SplitWith({13}, 13, {{11, {11, 12}}}), (Rows{13}));
  EXPECT_EQ(SplitWith({13}, 13, {}), (Rows{13}));
  EXPECT_EQ(SplitWith({}, 13, {{12, {12, 13}}}), Rows{});
}

TEST_F(HandedBackTest, EveryPaneOfASplitGivenComesBackSplitWhateverTheOrders) {
  ASSERT_TRUE(work_->Split(11, 12, GURL(), true));
  for (const Rows& panes : {Rows{12, 13}, Rows{11, 12, 13}}) {
    Rows gives = panes;
    do {
      Rows returns = panes;
      do {
        Space::Delete(work_->id());
        SetUp();
        if (panes.size() == 3) {
          ASSERT_TRUE(work_->Split(11, 12, GURL(), true));
        }
        const Rows split = work_->Panes(12);
        std::map<bc_id, Left> left;
        for (bc_id tab : gives) {
          left[tab] = Give(tab);
        }
        std::vector<HeldToday> held;
        for (bc_id tab : gives) {
          held.push_back({.tab = tab,
                          .node = left[tab].node,
                          .folder = left[tab].today_folder,
                          .split = left[tab].split});
        }
        const Today saved = TodayWith(*work_, held);
        for (bc_id tab : returns) {
          Return(tab, left[tab]);
        }
        std::string where = "gives";
        for (bc_id tab : gives) {
          where += " " + std::to_string(tab);
        }
        where += " returns";
        for (bc_id tab : returns) {
          where += " " + std::to_string(tab);
        }
        EXPECT_EQ(work_->today(), (Rows{11, 12, 13})) << where;
        EXPECT_EQ(work_->Panes(12), split) << where;
        EXPECT_EQ(saved.rows, work_->today()) << where;
      } while (std::ranges::next_permutation(returns).found);
    } while (std::ranges::next_permutation(gives).found);
  }
}

class Dice {
 public:
  explicit Dice(uint64_t seed) : seed_(seed) {}

  uint64_t Next() {
    uint64_t z = (seed_ += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return z ^ (z >> 31);
  }

  size_t Below(size_t n) { return n ? static_cast<size_t>(Next() % n) : 0; }

  bool OneIn(size_t n) { return Below(n) == 0; }

  template <typename T>
  void Shuffle(std::vector<T>& items) {
    for (size_t i = items.size(); i > 1; --i) {
      std::swap(items[i - 1], items[Below(i)]);
    }
  }

 private:
  uint64_t seed_;
};

std::string Show(const Rows& rows) {
  std::string shown;
  for (bc_id row : rows) {
    shown += std::to_string(row) + " ";
  }
  return shown;
}

struct Shape {
  Rows pinned;
  Rows today;
  Rows today_folders;
  std::map<bc_id, bc_id> folder_of;
  std::map<bc_id, Rows> panes;
  std::map<bc_id, std::string> nodes;
  std::map<bc_id, std::string> urls;

  bool operator==(const Shape&) const = default;
};

std::ostream& operator<<(std::ostream& out, const Shape& shape) {
  out << "pinned [" << Show(shape.pinned) << "] today [" << Show(shape.today) << "] folders [";
  for (const auto& [row, folder] : shape.folder_of) {
    out << row << ">" << folder << " ";
  }
  out << "] panes [";
  for (const auto& [tab, panes] : shape.panes) {
    if (panes.size() > 1) {
      out << tab << ":" << Show(panes);
    }
  }
  return out << "]";
}

class HandedBackPropertyTest : public testing::Test {
 protected:
  static constexpr int kRuns = 400;

  void TearDown() override { Clear(); }

  void Clear() {
    handed_.clear();
    if (home_) {
      Space::Delete(home_->id());
      home_ = nullptr;
    }
  }

  void Build(Dice& dice) {
    Clear();
    home_ = Space::Create("Prop");
    std::vector<bc_id> folders = {0};
    bc_id next = 1;
    for (size_t rows = 2 + dice.Below(9); rows > 0; --rows) {
      const bc_id in = folders[dice.Below(folders.size())];
      if (dice.OneIn(4)) {
        if (const bc_id folder = home_->AddFolder("F", in, dice.Below(4))) {
          folders.push_back(folder);
        }
      } else {
        home_->AddPinned(next, in, dice.Below(4), Url(next));
        ++next;
      }
    }
    next = 100;
    for (size_t rows = 1 + dice.Below(8); rows > 0; --rows) {
      home_->AddAt(next++, dice.OneIn(2) ? SIZE_MAX : dice.Below(rows));
    }
    for (size_t splits = dice.Below(5); splits > 0; --splits) {
      const Rows all = Tabs();
      const bc_id tab = all[dice.Below(all.size())];
      home_->Split(tab, all[dice.Below(all.size())], Url(tab));
    }
    for (size_t made = dice.Below(3); made > 0; --made) {
      const Rows& today = home_->today();
      if (today.size() < 2) {
        break;
      }
      const size_t first = dice.Below(today.size() - 1);
      const size_t end = std::min(today.size(), first + 2 + dice.Below(2));
      home_->AddTodayFolder("T", Rows(today.begin() + first, today.begin() + end));
    }
  }

  Rows Tabs() const {
    Rows tabs;
    for (bc_id row : home_->pinned_rows()) {
      if (!home_->IsFolder(row)) {
        tabs.push_back(row);
      }
    }
    std::ranges::copy(home_->today(), std::back_inserter(tabs));
    return tabs;
  }

  Shape ShapeOf() const {
    Shape shape{.pinned = home_->pinned_rows(),
                .today = home_->today(),
                .today_folders = home_->TodayFolders()};
    for (const Rows* rows : {&shape.pinned, &shape.today, &shape.today_folders}) {
      for (bc_id row : *rows) {
        shape.folder_of[row] = home_->FolderOf(row);
        const Space::Node* node = home_->NodeOf(row);
        shape.nodes[row] = node ? node->id.AsLowercaseString() + " " +
                                      node->position.ToDebugString()
                                : std::string();
        if (!home_->IsFolder(row)) {
          shape.panes[row] = home_->Panes(row);
          shape.urls[row] = home_->PinnedUrl(row).possibly_invalid_spec();
        }
      }
    }
    return shape;
  }

  Left Give(bc_id tab) {
    Left left{.node = *home_->NodeOf(tab),
              .split = home_->Panes(tab),
              .pin = PinOf(*home_, tab),
              .today_folder = TodayFolderOf(*home_, tab)};
    std::map<bc_id, Rows> handed;
    for (const auto& [given, earlier] : handed_) {
      handed[given] = earlier.split;
    }
    left.split = SplitWith(std::move(left.split), tab, handed);
    if (left.split.size() < 2) {
      left.split.clear();
    }
    home_->Remove(tab);
    handed_[tab] = left;
    return left;
  }

  void Return(bc_id tab, const Left& left) {
    handed_.erase(tab);
    home_->AddAt(tab, 0);
    Put(*home_, tab, left.node, left.split, left.pin, left.today_folder);
  }

  std::string Broken() const {
    const Rows& pinned = home_->pinned_rows();
    const Rows& today = home_->today();
    std::set<bc_id> seen;
    for (const Rows* rows : {&pinned, &today}) {
      for (bc_id row : *rows) {
        if (!seen.insert(row).second) {
          return "row " + std::to_string(row) + " twice";
        }
      }
    }
    Rows open;
    for (bc_id row : pinned) {
      while (!open.empty() && home_->FolderOf(row) != open.back() &&
             !home_->Within(row, open.back())) {
        open.pop_back();
      }
      if (home_->FolderOf(row) != (open.empty() ? 0 : open.back())) {
        return "pinned row " + std::to_string(row) + " outside its folder";
      }
      if (home_->IsFolder(row)) {
        if (home_->IsTodayFolder(row)) {
          return "today's folder " + std::to_string(row) + " among the pinned";
        }
        open.push_back(row);
      } else if (home_->FolderOf(row) && home_->IsTodayFolder(home_->FolderOf(row))) {
        return "pinned tab " + std::to_string(row) + " in a today's folder";
      }
    }
    for (bc_id folder : home_->TodayFolders()) {
      const Rows in = home_->TodayFolderTabs(folder);
      if (in.empty()) {
        return "empty today's folder " + std::to_string(folder);
      }
      const size_t first = std::ranges::find(today, in.front()) - today.begin();
      if (first + in.size() > today.size() ||
          !std::ranges::equal(in, Rows(today.begin() + first, today.begin() + first + in.size()))) {
        return "today's folder " + std::to_string(folder) + " not one run";
      }
    }
    for (const Rows* rows : {&pinned, &today}) {
      for (bc_id row : *rows) {
        if (home_->IsFolder(row)) {
          continue;
        }
        const Rows panes = home_->Panes(row);
        if (panes.size() > Space::kMaxPanes) {
          return "split of " + std::to_string(row) + " too wide";
        }
        const size_t first = std::ranges::find(*rows, panes.front()) - rows->begin();
        if (first + panes.size() > rows->size() ||
            !std::ranges::equal(panes,
                                Rows(rows->begin() + first, rows->begin() + first + panes.size()))) {
          return "split of " + std::to_string(row) + " not side by side";
        }
        for (bc_id pane : panes) {
          if (home_->FolderOf(pane) != home_->FolderOf(row)) {
            return "split of " + std::to_string(row) + " across folders";
          }
        }
      }
    }
    return std::string();
  }

  static Rows Without(Rows rows, bc_id tab) {
    std::erase(rows, tab);
    return rows;
  }

  static GURL Url(bc_id tab) { return GURL("https://example.com/" + std::to_string(tab)); }

  base::test::TaskEnvironment task_environment_;
  Space* home_ = nullptr;
  std::map<bc_id, Left> handed_;
};

TEST_F(HandedBackPropertyTest, EveryTabGivenAndReturnedLeavesTheSpaceAsItWas) {
  size_t returned = 0;
  size_t between = 0;
  for (int seed = 0; seed < kRuns; ++seed) {
    Dice dice(seed);
    Build(dice);
    ASSERT_EQ(Broken(), "") << "seed " << seed;
    for (bc_id tab : Tabs()) {
      const Shape before = ShapeOf();
      const Left left = Give(tab);
      ASSERT_FALSE(home_->Has(tab));
      const bool pinned = left.pin.has_value();
      const Pinned saved_pinned =
          pinned ? PinnedWith(*home_, {{.tab = tab,
                                        .node = left.node,
                                        .pin = *left.pin,
                                        .split = left.split}})
                 : Pinned();
      const Today saved_today =
          pinned ? Today()
                 : TodayWith(*home_, {{.tab = tab,
                                       .node = left.node,
                                       .folder = left.today_folder,
                                       .split = left.split}});
      Return(tab, left);
      ++returned;
      ASSERT_EQ(ShapeOf(), before) << "seed " << seed << " tab " << tab;
      if (left.split.size() > 2 && left.split.front() != tab && left.split.back() != tab) {
        ++between;
      }
      const Rows& rows = pinned ? home_->pinned_rows() : home_->today();
      EXPECT_EQ(pinned ? saved_pinned.rows : saved_today.rows, rows)
          << "seed " << seed << " tab " << tab;
      const std::optional<Place> place =
          pinned ? PlaceOf(saved_pinned.rows, saved_pinned.folders, tab)
                 : PlaceOf(saved_today.rows, saved_today.folders, tab);
      ASSERT_TRUE(place) << "seed " << seed << " tab " << tab;
      EXPECT_EQ(place->index, static_cast<size_t>(std::ranges::find(rows, tab) - rows.begin()))
          << "seed " << seed << " tab " << tab;
      EXPECT_EQ(place->folder, pinned ? home_->FolderOf(tab) : TodayFolderOf(*home_, tab))
          << "seed " << seed << " tab " << tab;
    }
  }
  EXPECT_GT(returned, static_cast<size_t>(kRuns) * 4);
  EXPECT_GT(between, 10u);
}

TEST_F(HandedBackPropertyTest, TabsGivenTogetherComeBackInAnyOrderAndAreSavedWhereTheyComeBack) {
  int tried = 0;
  int together = 0;
  for (int seed = 0; seed < kRuns * 4; ++seed) {
    Dice dice(seed);
    Build(dice);
    Rows given = Tabs();
    dice.Shuffle(given);
    given.resize(1 + dice.Below(std::min<size_t>(4, given.size())));
    if (dice.OneIn(2)) {
      for (bc_id pane : home_->Panes(given.front())) {
        if (!std::ranges::contains(given, pane)) {
          given.push_back(pane);
        }
      }
      dice.Shuffle(given);
    }
    const size_t splits_given = std::ranges::count_if(given, [&](bc_id tab) {
      return std::ranges::count_if(home_->Panes(tab), [&](bc_id pane) {
               return std::ranges::contains(given, pane);
             }) > 1;
    });
    const bool empties_a_folder = std::ranges::any_of(home_->TodayFolders(), [&](bc_id folder) {
      return std::ranges::all_of(home_->TodayFolderTabs(folder),
                                 [&](bc_id tab) { return std::ranges::contains(given, tab); });
    });
    if (empties_a_folder) {
      continue;
    }
    ++tried;
    together += splits_given > 0;
    const Shape before = ShapeOf();
    std::map<bc_id, Left> left;
    for (bc_id tab : given) {
      left[tab] = Give(tab);
    }
    std::vector<Held> held_pins;
    std::vector<HeldToday> held_today;
    dice.Shuffle(given);
    for (bc_id tab : given) {
      if (left[tab].pin) {
        held_pins.push_back({.tab = tab,
                             .node = left[tab].node,
                             .pin = *left[tab].pin,
                             .split = left[tab].split});
      } else {
        held_today.push_back({.tab = tab,
                              .node = left[tab].node,
                              .folder = left[tab].today_folder,
                              .split = left[tab].split});
      }
    }
    const Pinned saved_pinned = PinnedWith(*home_, held_pins);
    const Today saved_today = TodayWith(*home_, held_today);
    dice.Shuffle(given);
    for (bc_id tab : given) {
      Return(tab, left[tab]);
      ASSERT_EQ(Broken(), "") << "seed " << seed << " tab " << tab;
    }
    EXPECT_EQ(ShapeOf(), before) << "seed " << seed << " given " << Show(given);
    EXPECT_EQ(saved_pinned.rows, home_->pinned_rows()) << "seed " << seed;
    EXPECT_EQ(saved_today.rows, home_->today()) << "seed " << seed;
    for (const Held& each : held_pins) {
      EXPECT_EQ(saved_pinned.folders.at(each.tab), home_->FolderOf(each.tab)) << "seed " << seed;
    }
    for (const HeldToday& each : held_today) {
      auto folder = saved_today.folders.find(each.tab);
      EXPECT_EQ(folder == saved_today.folders.end() ? 0 : folder->second,
                TodayFolderOf(*home_, each.tab))
          << "seed " << seed << " tab " << each.tab;
    }
  }
  EXPECT_GT(tried, kRuns * 2);
  EXPECT_GT(together, kRuns / 4);
}

TEST_F(HandedBackPropertyTest, WhateverChangesMeanwhileNoTabIsDroppedOrDoubledOrMovesAnother) {
  for (int seed = 0; seed < kRuns * 4; ++seed) {
    Dice dice(seed);
    Build(dice);
    Rows given = Tabs();
    dice.Shuffle(given);
    given.resize(1 + dice.Below(std::min<size_t>(3, given.size())));
    std::map<bc_id, Left> left;
    for (bc_id tab : given) {
      left[tab] = Give(tab);
    }
    bc_id next = 200;
    for (size_t changes = dice.Below(6); changes > 0; --changes) {
      const Rows tabs = Tabs();
      const Rows& pinned = home_->pinned_rows();
      const Rows today_folders = home_->TodayFolders();
      switch (dice.Below(7)) {
        case 0:
          if (!tabs.empty()) {
            home_->Remove(tabs[dice.Below(tabs.size())]);
          }
          break;
        case 1:
          home_->AddAt(next++, dice.Below(home_->today().size() + 1));
          break;
        case 2:
          if (!pinned.empty()) {
            const bc_id row = pinned[dice.Below(pinned.size())];
            home_->AddPinned(next, home_->IsFolder(row) ? row : 0, dice.Below(3), Url(next));
            ++next;
          }
          break;
        case 3:
          if (!pinned.empty()) {
            home_->DeleteFolder(pinned[dice.Below(pinned.size())]);
          }
          break;
        case 4:
          if (!today_folders.empty()) {
            home_->DeleteFolder(today_folders[dice.Below(today_folders.size())]);
          }
          break;
        case 5:
          if (!tabs.empty()) {
            const bc_id tab = tabs[dice.Below(tabs.size())];
            if (home_->IsPinned(tab)) {
              home_->Unpin(tab);
            } else {
              home_->Pin(tab, &Url);
            }
          }
          break;
        case 6:
          if (tabs.size() > 1) {
            const bc_id tab = tabs[dice.Below(tabs.size())];
            home_->Split(tab, tabs[dice.Below(tabs.size())], Url(tab));
          }
          break;
      }
      ASSERT_EQ(Broken(), "") << "seed " << seed << " before any return";
    }
    dice.Shuffle(given);
    for (bc_id tab : given) {
      const Rows pinned_before = home_->pinned_rows();
      const Rows today_before = home_->today();
      Return(tab, left[tab]);
      const std::string where = "seed " + std::to_string(seed) + " tab " + std::to_string(tab);
      ASSERT_EQ(Broken(), "") << where;
      EXPECT_EQ(Without(home_->pinned_rows(), tab), pinned_before) << where;
      EXPECT_EQ(Without(home_->today(), tab), today_before) << where;
      EXPECT_TRUE(home_->Has(tab)) << where;
      EXPECT_EQ(home_->IsPinned(tab), left[tab].pin.has_value()) << where;
      if (left[tab].pin) {
        EXPECT_EQ(home_->PinnedUrl(tab), left[tab].pin->url) << where;
      }
      ASSERT_TRUE(home_->NodeOf(tab)) << where;
      EXPECT_EQ(home_->NodeOf(tab)->id, left[tab].node.id) << where;
    }
  }
}

TEST(HandedBackPlaceTest, APlaceIsTheFirstRowOfTheTabAndTheFolderItWasHandedIn) {
  for (int seed = 0; seed < 20000; ++seed) {
    Dice dice(seed);
    Rows rows;
    for (size_t count = dice.Below(8); count > 0; --count) {
      rows.push_back(dice.Below(6));
    }
    std::map<bc_id, bc_id> folders;
    for (size_t count = dice.Below(4); count > 0; --count) {
      folders[dice.Below(6)] = dice.Below(3);
    }
    for (bc_id tab = 0; tab < 7; ++tab) {
      const std::optional<Place> place = PlaceOf(rows, folders, tab);
      const auto first = std::ranges::find(rows, tab);
      ASSERT_EQ(place.has_value(), first != rows.end()) << "seed " << seed;
      if (place) {
        EXPECT_EQ(place->index, static_cast<size_t>(first - rows.begin()));
        EXPECT_EQ(place->folder, folders.contains(tab) ? folders.at(tab) : 0u);
      }
    }
  }
}

}
}
