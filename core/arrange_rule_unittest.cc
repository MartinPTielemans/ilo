#include "browser_core/arrange_rule.h"

#include <string>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::arrange_rule {
namespace {

TEST(ArrangeRule, AWebPageOfTheUsersOwnArranges) {
  EXPECT_TRUE(MayStart("example.com", false, false));
}

TEST(ArrangeRule, ATabInAnAgentsSpaceNeverArranges) {
  EXPECT_FALSE(MayStart("example.com", false, true));
}

TEST(ArrangeRule, NorAPrivateWindowsTabOrAPageWithNoSite) {
  EXPECT_FALSE(MayStart("example.com", true, false));
  EXPECT_FALSE(MayStart("", false, false));
}

TEST(ArrangeRule, GivingATabToAnAgentEndsArrangeBeforeTheMove) {
  std::vector<std::string> done;
  const bool moved = GiveToAgent([&] { done.push_back("end arrange"); },
                                 [&] {
                                   done.push_back("move");
                                   return true;
                                 });
  EXPECT_TRUE(moved);
  EXPECT_EQ(done, (std::vector<std::string>{"end arrange", "move"}));
}

TEST(ArrangeRule, AMoveThatFailsIsSaidAndArrangeStaysEnded) {
  std::vector<std::string> done;
  const bool moved = GiveToAgent([&] { done.push_back("end arrange"); },
                                 [&] {
                                   done.push_back("move");
                                   return false;
                                 });
  EXPECT_FALSE(moved);
  EXPECT_EQ(done, (std::vector<std::string>{"end arrange", "move"}));
}

}
}
