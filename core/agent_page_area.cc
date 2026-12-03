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

void FollowedScreens::Follow(uint64_t tab) {
  tabs_.insert(tab);
}

bool FollowedScreens::Unfollow(uint64_t tab) {
  return tabs_.erase(tab) > 0;
}

std::vector<uint64_t> FollowedScreens::Left(base::FunctionRef<bool(uint64_t)> in_agent_space) {
  std::vector<uint64_t> left;
  std::erase_if(tabs_, [&](uint64_t tab) {
    if (in_agent_space(tab)) {
      return false;
    }
    left.push_back(tab);
    return true;
  });
  return left;
}

}
