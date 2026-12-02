#include "browser_core/agent_page_area.h"

#include <algorithm>

namespace browser_core {

AgentPagePlace PlaceAgentPage(const std::vector<gfx::Size>& front_to_back, const gfx::Size& last) {
  const auto front =
      std::ranges::find_if(front_to_back, [](const gfx::Size& area) { return !area.IsEmpty(); });
  if (front == front_to_back.end()) {
    return {.window = std::nullopt, .area = last};
  }
  return {.window = static_cast<size_t>(front - front_to_back.begin()), .area = *front};
}

}
