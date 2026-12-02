#include "browser_core/agent_page_area.h"

#include <optional>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"
#include "ui/gfx/geometry/size.h"

namespace browser_core {
namespace {

TEST(AgentPageAreaTest, TheFrontWindowsPageArea) {
  EXPECT_EQ(AgentPageArea({gfx::Size(1440, 860), gfx::Size(900, 700)}, gfx::Size(1000, 600)),
            gfx::Size(1440, 860));
}

TEST(AgentPageAreaTest, AWindowNotLaidOutYetIsPassedOver) {
  EXPECT_EQ(AgentPageArea({gfx::Size(), gfx::Size(900, 700)}, gfx::Size(1000, 600)),
            gfx::Size(900, 700));
}

TEST(AgentPageAreaTest, WithNoWindowTheLastOnesArea) {
  EXPECT_EQ(AgentPageArea({}, gfx::Size(1000, 600)), gfx::Size(1000, 600));
  EXPECT_EQ(AgentPageArea({gfx::Size()}, gfx::Size(1000, 600)), gfx::Size(1000, 600));
}

TEST(AgentPageAreaTest, NoneBeforeAnyWindowLaidOutAPage) {
  EXPECT_TRUE(AgentPageArea({}, gfx::Size()).IsEmpty());
}

TEST(AgentPageWindowTest, TheWindowWhosePageAreaItTakes) {
  const std::vector<gfx::Size> front_to_back = {gfx::Size(), gfx::Size(900, 700),
                                                gfx::Size(1440, 860)};
  const std::optional<size_t> window = AgentPageWindow(front_to_back);
  ASSERT_EQ(window, std::optional<size_t>(1));
  EXPECT_EQ(front_to_back[*window], AgentPageArea(front_to_back, gfx::Size(1000, 600)));
}

TEST(AgentPageWindowTest, NoneWhileNoWindowHasLaidOutAPage) {
  EXPECT_EQ(AgentPageWindow({}), std::nullopt);
  EXPECT_EQ(AgentPageWindow({gfx::Size(), gfx::Size()}), std::nullopt);
}

}
}
