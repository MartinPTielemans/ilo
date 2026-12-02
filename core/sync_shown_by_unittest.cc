#include "browser_core/sync_shown_by.h"

#include <string>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::sync_spaces {
namespace {

constexpr char kHere[] = "laptop";
constexpr char kDesk[] = "desk";

const std::vector<std::string> kAccount = {kHere, kDesk};

TEST(SyncShownBy, ATabAnotherComputerShowsIsShownElsewhere) {
  EXPECT_TRUE(ShownElsewhere(kDesk, kHere, kAccount));
  EXPECT_FALSE(ShownElsewhere(kHere, kHere, kAccount));
  EXPECT_FALSE(ShownElsewhere("", kHere, kAccount));
}

TEST(SyncShownBy, AComputerThatLeftTheAccountShowsNothing) {
  EXPECT_FALSE(ShownElsewhere(kDesk, kHere, {kHere}));
  EXPECT_TRUE(ShownElsewhere(kDesk, kHere, {}));
}

TEST(SyncShownBy, AComputerSaysItShowsATabAndStopsSaying) {
  EXPECT_EQ(ShownBy(true, kHere, "", kAccount), kHere);
  EXPECT_EQ(ShownBy(false, kHere, kHere, kAccount), "");
  EXPECT_EQ(ShownBy(false, kHere, "", kAccount), "");
}

TEST(SyncShownBy, AnotherComputersSayStandsUntilItTakesItBack) {
  EXPECT_EQ(ShownBy(false, kHere, kDesk, kAccount), kDesk);
  EXPECT_EQ(ShownBy(true, kHere, kDesk, kAccount), kDesk);
  EXPECT_EQ(ShownBy(false, "", kDesk, kAccount), kDesk);
  EXPECT_EQ(ShownBy(true, kHere, kDesk, {kHere}), kHere);
  EXPECT_EQ(ShownBy(false, kHere, kDesk, {kHere}), "");
}

}
}
