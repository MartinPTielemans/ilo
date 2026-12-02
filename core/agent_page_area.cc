#include "browser_core/agent_page_area.h"

#include <algorithm>

namespace browser_core {

std::optional<size_t> AgentPageWindow(const std::vector<gfx::Size>& front_to_back) {
  const auto front =
      std::ranges::find_if(front_to_back, [](const gfx::Size& area) { return !area.IsEmpty(); });
  if (front == front_to_back.end()) {
    return std::nullopt;
  }
  return static_cast<size_t>(front - front_to_back.begin());
}

gfx::Size AgentPageArea(const std::vector<gfx::Size>& front_to_back, const gfx::Size& last) {
  const std::optional<size_t> front = AgentPageWindow(front_to_back);
  return front ? front_to_back[*front] : last;
}

}
