#include "browser_core/handed_history.h"

#include <cstddef>
#include <cstdint>
#include <utility>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::handed_history {
namespace {

class Tab {
 public:
  Tab(std::vector<int> entries, size_t on) : entries_(std::move(entries)), on_(on) {}

  int on() const { return entries_[on_]; }

  void Bind() { bounds_.Set(kId, entries_, on()); }
  void BindWithoutPage() { bounds_.Set(kId, {}, 0); }
  void Rebind() {
    if (bounds_.Has(kId)) {
      Bind();
    }
  }
  void TakeOver() { held_ = true; }
  void HandBack() {
    held_ = false;
    Rebind();
  }
  void Leave() { bounds_.Free(kId); }

  void Open(int entry) {
    entries_.resize(on_ + 1);
    entries_.push_back(entry);
    ++on_;
  }

  bool Back() { return Step(-1, false); }
  bool Forward() { return Step(1, false); }
  bool GoToEntry(int offset) { return Step(offset, false); }
  bool CanBack() const { return May(-1); }
  bool CanForward() const { return May(1); }
  bool HistoryGo(int offset) { return Step(offset, true); }
  bool NavigationBack() { return Step(-1, true); }
  bool NavigationForward() { return Step(1, true); }
  bool TraverseTo(int entry) {
    for (size_t i = 0; i < entries_.size(); ++i) {
      if (entries_[i] == entry) {
        return GoTo(i, true);
      }
    }
    return false;
  }

 private:
  bool Has(int index) const { return index >= 0 && index < static_cast<int>(entries_.size()); }

  bool May(int offset) const {
    const int index = static_cast<int>(on_) + offset;
    return Has(index) && bounds_.MayGoTo(kId, entries_[index], held_, false);
  }

  bool Step(int offset, bool from_page) {
    const int index = static_cast<int>(on_) + offset;
    return Has(index) && GoTo(static_cast<size_t>(index), from_page);
  }

  bool GoTo(size_t index, bool from_page) {
    if (!bounds_.MayGoTo(kId, entries_[index], held_, from_page)) {
      return false;
    }
    on_ = index;
    return true;
  }

  static constexpr uint64_t kId = 7;

  std::vector<int> entries_;
  size_t on_;
  bool held_ = false;
  Bounds bounds_;
};

Tab Handed() {
  Tab tab({1, 2, 3}, 1);
  tab.Bind();
  return tab;
}

TEST(HandedHistory, TheAgentsBackStopsAtTheEntryTheTabWasHandedOn) {
  Tab tab = Handed();
  EXPECT_FALSE(tab.Back());
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, TheAgentsForwardDoesntReachWhatTheUserHadAhead) {
  Tab tab = Handed();
  EXPECT_FALSE(tab.Forward());
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, ThePagesHistoryBackAndForwardStopThere) {
  Tab tab = Handed();
  EXPECT_FALSE(tab.HistoryGo(-1));
  EXPECT_FALSE(tab.HistoryGo(1));
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, ThePagesHistoryGoDoesntJumpBehindTheEntryTheTabWasHandedOn) {
  Tab tab = Handed();
  tab.Open(10);
  tab.Open(11);
  EXPECT_FALSE(tab.HistoryGo(-3));
  EXPECT_EQ(tab.on(), 11);
  EXPECT_TRUE(tab.HistoryGo(-2));
  EXPECT_EQ(tab.on(), 2);
  EXPECT_FALSE(tab.HistoryGo(-1));
}

TEST(HandedHistory, ThePagesNavigationBackAndForwardStopThere) {
  Tab tab = Handed();
  EXPECT_FALSE(tab.NavigationBack());
  EXPECT_FALSE(tab.NavigationForward());
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, ThePagesTraverseToReachesNoEntryOfTheUsers) {
  Tab tab = Handed();
  tab.Open(10);
  EXPECT_FALSE(tab.TraverseTo(3));
  EXPECT_FALSE(tab.TraverseTo(1));
  EXPECT_EQ(tab.on(), 10);
  EXPECT_TRUE(tab.TraverseTo(2));
}

TEST(HandedHistory, TraverseToDoesntReachWhatTheUserHadAhead) {
  Tab tab = Handed();
  EXPECT_FALSE(tab.TraverseTo(3));
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, TheThreadGoesBackAndForthAmongItsOwnEntriesByEveryRoad) {
  Tab tab = Handed();
  tab.Open(10);
  tab.Open(11);
  EXPECT_TRUE(tab.Back());
  EXPECT_EQ(tab.on(), 10);
  EXPECT_TRUE(tab.Forward());
  EXPECT_TRUE(tab.HistoryGo(-1));
  EXPECT_TRUE(tab.HistoryGo(1));
  EXPECT_TRUE(tab.NavigationBack());
  EXPECT_TRUE(tab.NavigationForward());
  EXPECT_TRUE(tab.TraverseTo(10));
  EXPECT_EQ(tab.on(), 10);
  EXPECT_TRUE(tab.Back());
  EXPECT_EQ(tab.on(), 2);
  EXPECT_TRUE(tab.Forward());
  EXPECT_EQ(tab.on(), 10);
}

TEST(HandedHistory, AnEntryMadeInThePlaceOfOneOfTheUsersIsTheThreads) {
  Tab tab = Handed();
  tab.Open(10);
  EXPECT_TRUE(tab.Back());
  EXPECT_TRUE(tab.Forward());
  EXPECT_EQ(tab.on(), 10);
}

TEST(HandedHistory, WhileTheUserHoldsTheTabTheirBackGoesBehindTheEntryItWasHandedOn) {
  Tab tab = Handed();
  tab.Open(10);
  tab.TakeOver();
  EXPECT_TRUE(tab.Back());
  EXPECT_TRUE(tab.Back());
  EXPECT_EQ(tab.on(), 1);
  EXPECT_TRUE(tab.Forward());
  EXPECT_TRUE(tab.GoToEntry(-1));
  EXPECT_EQ(tab.on(), 1);
}

TEST(HandedHistory, WhileTheUserHoldsTheTabThePagesHistoryBackStaysBound) {
  Tab tab = Handed();
  tab.TakeOver();
  EXPECT_FALSE(tab.HistoryGo(-1));
  EXPECT_FALSE(tab.HistoryGo(1));
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, WhileTheUserHoldsTheTabThePagesHistoryGoStaysBound) {
  Tab tab = Handed();
  tab.Open(10);
  tab.Open(11);
  tab.TakeOver();
  EXPECT_FALSE(tab.HistoryGo(-3));
  EXPECT_EQ(tab.on(), 11);
}

TEST(HandedHistory, WhileTheUserHoldsTheTabThePagesNavigationBackStaysBound) {
  Tab tab = Handed();
  tab.TakeOver();
  EXPECT_FALSE(tab.NavigationBack());
  EXPECT_FALSE(tab.NavigationForward());
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, WhileTheUserHoldsTheTabThePagesTraverseToStaysBound) {
  Tab tab = Handed();
  tab.Open(10);
  tab.TakeOver();
  EXPECT_FALSE(tab.TraverseTo(1));
  EXPECT_EQ(tab.on(), 10);
}

TEST(HandedHistory, WhileTheUserHoldsTheTabAPageGoesBackToAnEntryTheThreadMade) {
  Tab tab = Handed();
  tab.Open(10);
  tab.Open(11);
  tab.TakeOver();
  EXPECT_TRUE(tab.HistoryGo(-1));
  EXPECT_TRUE(tab.NavigationForward());
  EXPECT_TRUE(tab.TraverseTo(10));
  EXPECT_TRUE(tab.HistoryGo(-1));
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, APageTheUserWentBackToWhileHoldingGoesNoFurtherByItself) {
  Tab tab({1, 2, 3, 4}, 2);
  tab.Bind();
  tab.TakeOver();
  ASSERT_TRUE(tab.Back());
  EXPECT_EQ(tab.on(), 2);
  EXPECT_FALSE(tab.HistoryGo(-1));
  EXPECT_FALSE(tab.TraverseTo(4));
  EXPECT_EQ(tab.on(), 2);
}

TEST(HandedHistory, BackAndForwardAreLitOnlyOverAnEntryTheTabMayBeTakenTo) {
  Tab tab = Handed();
  EXPECT_FALSE(tab.CanBack());
  EXPECT_FALSE(tab.CanForward());
  tab.Open(10);
  EXPECT_TRUE(tab.CanBack());
  EXPECT_FALSE(tab.CanForward());
  ASSERT_TRUE(tab.Back());
  EXPECT_FALSE(tab.CanBack());
  EXPECT_TRUE(tab.CanForward());
}

TEST(HandedHistory, WhileTheUserHoldsTheTabBackAndForwardAreLitAsTheirs) {
  Tab tab = Handed();
  tab.TakeOver();
  EXPECT_TRUE(tab.CanBack());
  EXPECT_TRUE(tab.CanForward());
  tab.HandBack();
  EXPECT_FALSE(tab.CanBack());
  EXPECT_FALSE(tab.CanForward());
}

TEST(HandedHistory, AtHandBackTheBoundMovesToTheEntryTheTabIsOn) {
  Tab tab = Handed();
  tab.Open(10);
  tab.TakeOver();
  ASSERT_TRUE(tab.GoToEntry(-2));
  tab.HandBack();
  EXPECT_FALSE(tab.Forward());
  EXPECT_FALSE(tab.HistoryGo(2));
  EXPECT_FALSE(tab.TraverseTo(2));
  EXPECT_FALSE(tab.TraverseTo(10));
  EXPECT_EQ(tab.on(), 1);
  tab.Open(20);
  EXPECT_TRUE(tab.Back());
  EXPECT_EQ(tab.on(), 1);
  EXPECT_FALSE(tab.Back());
}

TEST(HandedHistory, AtHandBackAnEntryTheUserMadeWhileHoldingIsTheirsToo) {
  Tab tab = Handed();
  tab.TakeOver();
  tab.Open(30);
  tab.Open(31);
  tab.HandBack();
  EXPECT_FALSE(tab.Back());
  EXPECT_FALSE(tab.HistoryGo(-2));
  EXPECT_FALSE(tab.TraverseTo(2));
  EXPECT_EQ(tab.on(), 31);
}

TEST(HandedHistory, APageMadeAgainIsBoundAtTheEntryItComesBackOn) {
  Tab tab({41, 42, 43}, 1);
  tab.Bind();
  EXPECT_FALSE(tab.Back());
  EXPECT_FALSE(tab.Forward());
  tab.Open(50);
  EXPECT_TRUE(tab.Back());
  EXPECT_EQ(tab.on(), 42);
}

TEST(HandedHistory, ATabHandedOnItsOnlyEntryHasNothingBehindIt) {
  Tab tab({7}, 0);
  tab.Bind();
  EXPECT_FALSE(tab.Back());
  EXPECT_FALSE(tab.HistoryGo(-1));
  tab.Open(8);
  EXPECT_TRUE(tab.Back());
  EXPECT_FALSE(tab.Back());
}

TEST(HandedHistory, APageGivenBackToAPrivateThreadIsBoundAsAGivenTabIs) {
  Tab tab({1, 2, 3, 4}, 3);
  tab.Bind();
  EXPECT_FALSE(tab.CanBack());
  EXPECT_FALSE(tab.Back());
  EXPECT_FALSE(tab.GoToEntry(-3));
  EXPECT_FALSE(tab.HistoryGo(-1));
  EXPECT_FALSE(tab.TraverseTo(2));
  EXPECT_EQ(tab.on(), 4);
  tab.Open(5);
  tab.Open(6);
  EXPECT_TRUE(tab.Back());
  EXPECT_TRUE(tab.HistoryGo(-1));
  EXPECT_EQ(tab.on(), 4);
  EXPECT_FALSE(tab.Back());
  EXPECT_TRUE(tab.TraverseTo(6));
}

TEST(HandedHistory, ATabTheAgentOpenedGoesThroughAllOfItsHistory) {
  Tab tab({1, 2, 3}, 2);
  tab.TakeOver();
  tab.HandBack();
  EXPECT_TRUE(tab.Back());
  EXPECT_TRUE(tab.HistoryGo(-1));
  EXPECT_EQ(tab.on(), 1);
}

TEST(HandedHistory, ATabBoundWithoutItsPageIsBoundAsItsPageIsMade) {
  Tab tab({1, 2, 3}, 2);
  tab.BindWithoutPage();
  tab.Rebind();
  EXPECT_FALSE(tab.Back());
  EXPECT_EQ(tab.on(), 3);
}

TEST(HandedHistory, ATabsHistoryIsUnboundAsItLeavesTheAgentsSpace) {
  Tab tab({1, 2, 3}, 2);
  tab.Bind();
  tab.Leave();
  tab.HandBack();
  EXPECT_TRUE(tab.HistoryGo(-2));
  EXPECT_EQ(tab.on(), 1);
}

}
}
