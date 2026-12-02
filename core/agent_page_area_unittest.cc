#include "browser_core/agent_page_area.h"

#include <cstdint>
#include <optional>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"
#include "ui/gfx/geometry/size.h"

namespace browser_core {
namespace {

TEST(AgentPageAreaTest, TheFrontWindowsPageArea) {
  const AgentPagePlace place =
      PlaceAgentPage({gfx::Size(1440, 860), gfx::Size(900, 700)}, gfx::Size(1000, 600));
  EXPECT_EQ(place.area, gfx::Size(1440, 860));
  EXPECT_EQ(place.window, std::optional<size_t>(0));
}

TEST(AgentPageAreaTest, AWindowNotLaidOutYetIsPassedOver) {
  const AgentPagePlace place = PlaceAgentPage(
      {gfx::Size(), gfx::Size(900, 700), gfx::Size(1440, 860)}, gfx::Size(1000, 600));
  EXPECT_EQ(place.area, gfx::Size(900, 700));
  EXPECT_EQ(place.window, std::optional<size_t>(1));
}

TEST(AgentPageAreaTest, WithNoWindowTheLastOnesAreaAndNoScreen) {
  for (const std::vector<gfx::Size>& front_to_back :
       {std::vector<gfx::Size>{}, std::vector<gfx::Size>{gfx::Size(), gfx::Size()}}) {
    const AgentPagePlace place = PlaceAgentPage(front_to_back, gfx::Size(1000, 600));
    EXPECT_EQ(place.area, gfx::Size(1000, 600));
    EXPECT_EQ(place.window, std::nullopt);
  }
}

TEST(AgentPageAreaTest, NoneBeforeAnyWindowLaidOutAPage) {
  EXPECT_TRUE(PlaceAgentPage({}, gfx::Size()).area.IsEmpty());
}

TEST(FollowedScreensTest, APageLeftWithNoWindowStopsFollowingTheOneItHad) {
  FollowedScreens followed;
  followed.Follow(7);
  EXPECT_TRUE(followed.Unfollow(7));
  EXPECT_FALSE(followed.Unfollow(7));
}

TEST(FollowedScreensTest, APageThatNeverFollowedHasNothingToStop) {
  FollowedScreens followed;
  followed.Follow(7);
  EXPECT_FALSE(followed.Unfollow(8));
  EXPECT_TRUE(followed.Unfollow(7));
}

TEST(FollowedScreensTest, OnlyPagesOutOfAgentSpacesStop) {
  FollowedScreens followed;
  followed.Follow(1);
  followed.Follow(2);
  const auto in_agent_space = [](uint64_t tab) { return tab == 1; };
  EXPECT_EQ(followed.Left(in_agent_space), std::vector<uint64_t>{2});
  EXPECT_TRUE(followed.Left(in_agent_space).empty());
  EXPECT_TRUE(followed.Unfollow(1));
}

}
}
