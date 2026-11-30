#include "browser_core/handed_place.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::handed_place {
namespace {

constexpr Row kBefore = {.before = true};
constexpr Row kAfter = {};

TEST(HandedPlaceTest, BackBetweenTheTabsItWasBetween) {
  EXPECT_EQ(Among({kBefore, kBefore, kAfter}), 2u);
}

TEST(HandedPlaceTest, BackAtTheTopOrTheBottomIfThatsWhereItWas) {
  EXPECT_EQ(Among({kAfter, kAfter}), 0u);
  EXPECT_EQ(Among({kBefore, kBefore}), 2u);
}

TEST(HandedPlaceTest, AloneInASpaceWhoseOtherTabsClosed) {
  EXPECT_EQ(Among({}), 0u);
}

TEST(HandedPlaceTest, TabsOpenedSinceDontMoveIt) {
  EXPECT_EQ(Among({kBefore, kBefore, kBefore, kAfter}), 3u);
}

TEST(HandedPlaceTest, NeverInsideASplitView) {
  const Row joined = {.joined_above = true};
  EXPECT_EQ(Among({kBefore, joined, kAfter}), 2u);
  const Row third = {.joined_above = true};
  EXPECT_EQ(Among({kBefore, joined, third}), 3u);
}

TEST(HandedPlaceTest, OverASplitViewItStaysOverIt) {
  const Row joined = {.joined_above = true};
  EXPECT_EQ(Among({kBefore, kAfter, joined}), 1u);
}

TEST(HandedPlaceTest, AtTheTopWithNoPlaceKept) {
  EXPECT_EQ(Among({kAfter, kAfter, kAfter}), 0u);
}

TEST(HandedPlaceTest, BackBetweenTheTabsOfItsSplit) {
  EXPECT_EQ(InSplit({true, false}), 1u);
}

TEST(HandedPlaceTest, BackAtTheEndOfItsSplitThatItWasAt) {
  EXPECT_EQ(InSplit({false, false}), 0u);
  EXPECT_EQ(InSplit({true, true}), 2u);
}

TEST(HandedPlaceTest, BackBesideTheOneTabLeftOfItsSplit) {
  EXPECT_EQ(InSplit({true}), 1u);
  EXPECT_EQ(InSplit({false}), 0u);
}

TEST(HandedPlaceTest, AfterTheLastTabThatWasBeforeIt) {
  EXPECT_EQ(InSplit({false, true}), 2u);
}

TEST(HandedPlaceTest, ATabAddedToItsSplitSinceDoesntMoveIt) {
  EXPECT_EQ(InSplit({true, false, false}), 1u);
}

TEST(HandedPlaceTest, APinnedTabGoesBackIntoTheFolderThatHeldIt) {
  EXPECT_EQ(InFolder({true}), 0u);
  EXPECT_EQ(InFolder({true, true}), 0u);
  EXPECT_EQ(InFolder({true, false}), 0u);
}

TEST(HandedPlaceTest, OnceItsFolderIsGoneIntoTheOneThatHeldThat) {
  EXPECT_EQ(InFolder({false, true}), 1u);
  EXPECT_EQ(InFolder({false, false, true}), 2u);
}

TEST(HandedPlaceTest, OutsideEveryFolderOnceAllItWasInAreGone) {
  EXPECT_EQ(InFolder({false}), 1u);
  EXPECT_EQ(InFolder({false, false}), 2u);
}

TEST(HandedPlaceTest, OutsideEveryFolderIfItWasInNone) {
  EXPECT_EQ(InFolder({}), 0u);
}

TEST(HandedPlaceTest, AFavoriteGoesBackOntoItsTile) {
  EXPECT_TRUE(OnItsTile({.favorite = true, .same_profile = true}));
}

TEST(HandedPlaceTest, NotOntoATileThatIsAFavoriteNoLonger) {
  EXPECT_FALSE(OnItsTile({.favorite = false, .same_profile = true}));
}

TEST(HandedPlaceTest, NotOntoATileOfAnotherProfile) {
  EXPECT_FALSE(OnItsTile({.favorite = true, .same_profile = false}));
}

TEST(HandedPlaceTest, TheTabKeepingAHandedFavoritesTileGetsNoPage) {
  EXPECT_TRUE(KeepsATile(true, true));
}

TEST(HandedPlaceTest, AFavoriteNoMarkNamesGetsItsPage) {
  EXPECT_FALSE(KeepsATile(false, true));
}

TEST(HandedPlaceTest, OutOfTheFavoritesItGetsItsPage) {
  EXPECT_FALSE(KeepsATile(true, false));
}

TEST(HandedPlaceTest, ACloseOfATabAnAgentHasFromTheUserGivesItBack) {
  EXPECT_TRUE(CloseGivesBack(true, true));
}

TEST(HandedPlaceTest, ACloseOfAnAgentsOwnTabClosesIt) {
  EXPECT_FALSE(CloseGivesBack(false, true));
}

TEST(HandedPlaceTest, ACloseOfATabOfTheUsersClosesIt) {
  EXPECT_FALSE(CloseGivesBack(false, false));
}

TEST(HandedPlaceTest, ACloseOfATabThatIsBackClosesIt) {
  EXPECT_FALSE(CloseGivesBack(true, false));
}

}
}
