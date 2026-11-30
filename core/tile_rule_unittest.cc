#include "browser_core/tile_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using Shown = TileRule::Shown;

const int kViews[2] = {};
const int& kView = kViews[0];
const int& kOtherView = kViews[1];

TEST(TileRule, AnAgentsTabNoWindowShowsBecomesATile) {
  TileRule tiles;
  EXPECT_EQ(tiles.Show(1, &kView, true, false,
                       true),
            Shown::kNew);
  EXPECT_TRUE(tiles.Holds(1));
  EXPECT_FALSE(tiles.Holds(2));
}

TEST(TileRule, ASecondCallInTheSameViewOnlyFramesIt) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kFramed);
  EXPECT_EQ(tiles.End(1), &kView);
}

TEST(TileRule, ACallWithAnotherViewMovesItThere) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.Show(1, &kOtherView, true, false, true), Shown::kMoved);
  EXPECT_EQ(tiles.End(1), &kOtherView);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, RefusalsLeaveTheTabAsItWas) {
  TileRule tiles;
  EXPECT_EQ(tiles.Show(1, &kView, false, false, true), Shown::kUsersTab);
  EXPECT_EQ(tiles.Show(2, &kView, true, true, true), Shown::kWindowShows);
  EXPECT_EQ(tiles.Show(3, nullptr, true, false, true), Shown::kNoView);
  for (uint64_t tab : {1u, 2u, 3u}) {
    EXPECT_FALSE(tiles.Holds(tab));
  }
  tiles.Show(4, &kView, true, false, true);
  EXPECT_EQ(tiles.Show(4, &kOtherView, true, true, true), Shown::kWindowShows);
  EXPECT_EQ(tiles.End(4), &kView);
}

TEST(TileRule, OnlyATileShownToTakeTheWheelTakesIt) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.SetTakesWheel(1, false);
  EXPECT_FALSE(tiles.TakesWheel(1));
  tiles.SetTakesWheel(1, true);
  EXPECT_TRUE(tiles.TakesWheel(1));
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kFramed);
  tiles.SetTakesWheel(1, false);
  EXPECT_FALSE(tiles.TakesWheel(1));
  tiles.SetTakesWheel(2, true);
  EXPECT_FALSE(tiles.TakesWheel(2));
  EXPECT_EQ(tiles.Show(3, &kView, false, false, true), Shown::kUsersTab);
  tiles.SetTakesWheel(3, true);
  EXPECT_FALSE(tiles.TakesWheel(3));
  for (int way = 0; way < 3; way++) {
    tiles.Show(4, &kView, true, false, true);
    tiles.SetTakesWheel(4, true);
    switch (way) {
      case 0:
        tiles.End(4);
        break;
      case 1:
        tiles.ShowInCard(4);
        tiles.Left(4);
        break;
      default:
        tiles.Left(4);
    }
    EXPECT_FALSE(tiles.TakesWheel(4)) << way;
    tiles.Show(4, &kView, true, false, true);
    EXPECT_FALSE(tiles.TakesWheel(4)) << way;
    tiles.End(4);
  }
}

TEST(TileRule, ACardShowingTheTabKeepsIt) {
  TileRule tiles;
  EXPECT_EQ(tiles.ShowInCard(1), nullptr);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kCardShows);
  EXPECT_FALSE(tiles.Holds(1));
  EXPECT_EQ(tiles.End(1), nullptr);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kCardShows);
}

TEST(TileRule, ACardTakesATilesPage) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.ShowInCard(1), &kView);
  EXPECT_FALSE(tiles.Holds(1));
  EXPECT_EQ(tiles.Show(1, &kOtherView, true, false, true), Shown::kCardShows);
}

TEST(TileRule, AWindowOrTheTabClosingLetsTheCardGo) {
  TileRule tiles;
  tiles.ShowInCard(1);
  EXPECT_EQ(tiles.Left(1), nullptr);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kNew);
  EXPECT_EQ(tiles.Left(1), &kView);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, APlatformWithOnePageAWindowShowsNoTile) {
  TileRule tiles;
  EXPECT_EQ(tiles.Show(1, &kView, true, false, false), Shown::kNoPlatform);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, EndingIsTheWayBackAndHappensOnce) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.End(1), &kView);
  EXPECT_EQ(tiles.End(1), nullptr);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, AClosedOrUnknownTabIsAsChromiumHasIt) {
  TileRule tiles;
  EXPECT_FALSE(tiles.Holds(7));
  EXPECT_EQ(tiles.End(7), nullptr);
  tiles.Show(7, &kView, true, false, true);
  tiles.End(7);
  EXPECT_FALSE(tiles.Holds(7));
}

TEST(TileRule, AnEndedTileIsParkedUntilATileHasItsPageAgain) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_FALSE(tiles.Parked(1));
  EXPECT_EQ(tiles.End(1), &kView);
  EXPECT_TRUE(tiles.Parked(1));
  EXPECT_FALSE(tiles.Holds(1));
  EXPECT_TRUE(tiles.InTile(1));
  EXPECT_EQ(tiles.Show(1, &kOtherView, true, false, true), Shown::kNew);
  EXPECT_FALSE(tiles.Parked(1));
}

TEST(TileRule, ACardAWindowOrThePageGoingTakesAParkedPage) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.End(1);
  EXPECT_EQ(tiles.Show(1, &kView, true, true, true), Shown::kWindowShows);
  EXPECT_TRUE(tiles.Parked(1));
  EXPECT_EQ(tiles.Left(1), nullptr);
  EXPECT_FALSE(tiles.Parked(1));
  EXPECT_FALSE(tiles.InTile(1));
  tiles.Show(1, &kView, true, false, true);
  tiles.End(1);
  EXPECT_EQ(tiles.ShowInCard(1), nullptr);
  EXPECT_FALSE(tiles.Parked(1));
}

TEST(TileRule, APageInAWindowsPaneOrATileLiveOrParkedKeepsCrashed) {
  TileRule tiles;
  EXPECT_TRUE(tiles.KeepsCrashed(1, true));
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  EXPECT_FALSE(tiles.KeepsCrashed(2, false));
  tiles.End(1);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
}

TEST(TileRule, TwoDeadTilesStayCrashedWhenOneIsWatched) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.Show(2, &kOtherView, true, false, true);
  tiles.End(2);
  tiles.Show(1, &kOtherView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  EXPECT_TRUE(tiles.KeepsCrashed(2, false));
  tiles.End(1);
  tiles.Show(2, &kView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  EXPECT_TRUE(tiles.KeepsCrashed(2, false));
}

TEST(TileRule, APageNoWindowOrTileHasIsUnloadedIfItDied) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.Show(1, &kOtherView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  tiles.End(1);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  tiles.Left(1);
  EXPECT_TRUE(tiles.KeepsCrashed(1, true));
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  tiles.End(1);
  tiles.Left(1);
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  tiles.ShowInCard(1);
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
}

TEST(TileRule, APageAWindowLetsGoOfKeepsCrashedOnceATileHasIt) {
  TileRule tiles;
  EXPECT_TRUE(tiles.KeepsCrashed(1, true));
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kNew);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
}

TEST(TileRule, OnlyATilesPageIsParked) {
  TileRule tiles;
  EXPECT_EQ(tiles.End(7), nullptr);
  EXPECT_FALSE(tiles.Parked(7));
  tiles.ShowInCard(8);
  EXPECT_EQ(tiles.End(8), nullptr);
  EXPECT_FALSE(tiles.Parked(8));
}

TEST(TileRule, AnAgentsTileHoldsItsTabsDialogLiveAndParked) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_TRUE(tiles.HoldsDialog(1, true, false));
  tiles.End(1);
  EXPECT_TRUE(tiles.HoldsDialog(1, true, false));
}

TEST(TileRule, AHeldTabsTileHoldsNoDialog) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_FALSE(tiles.HoldsDialog(1, true, true));
}

TEST(TileRule, AWindowOrACardThatHasThePageLetsItsDialogGo) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.Left(1);
  EXPECT_FALSE(tiles.HoldsDialog(1, true, false));
  tiles.Show(2, &kView, true, false, true);
  tiles.End(2);
  tiles.ShowInCard(2);
  EXPECT_FALSE(tiles.HoldsDialog(2, true, false));
  EXPECT_FALSE(tiles.HoldsDialog(3, true, false));
}

}
}
