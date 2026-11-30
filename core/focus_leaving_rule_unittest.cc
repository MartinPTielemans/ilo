#include "browser_core/focus_leaving_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::focus_leaving_rule {
namespace {

TEST(FocusLeavingRule, TheUsersShownTabAsksTheApp) {
  int asked = 0;
  EXPECT_EQ(Leave(false, true,
                  [&] {
                    ++asked;
                    return true;
                  }),
            Kept::kByApp);
  EXPECT_EQ(asked, 1);
}

TEST(FocusLeavingRule, ThePageKeepsItWhenTheAppDoesnt) {
  EXPECT_EQ(Leave(false, true, [] { return false; }), Kept::kByPage);
}

TEST(FocusLeavingRule, AnAgentsTabNeverAsksTheApp) {
  for (bool shown : {true, false}) {
    int asked = 0;
    EXPECT_EQ(Leave(true, shown,
                    [&] {
                      ++asked;
                      return true;
                    }),
              Kept::kAgentsPage);
    EXPECT_EQ(asked, 0);
  }
}

TEST(FocusLeavingRule, NorATabNoWindowShows) {
  int asked = 0;
  EXPECT_EQ(Leave(false, false,
                  [&] {
                    ++asked;
                    return true;
                  }),
            Kept::kUnshown);
  EXPECT_EQ(asked, 0);
}

TEST(FocusLeavingRule, TabFromTheRingGivesTheUsersPageTheKeyboard) {
  int given = 0;
  EXPECT_TRUE(Enter(false, [&] { ++given; }));
  EXPECT_EQ(given, 1);
}

TEST(FocusLeavingRule, ButNeverAnAgentsTabTheUserDoesntHold) {
  int given = 0;
  EXPECT_FALSE(Enter(true, [&] { ++given; }));
  EXPECT_EQ(given, 0);
}

}
}
