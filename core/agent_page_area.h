#ifndef BROWSER_CORE_AGENT_PAGE_AREA_H_
#define BROWSER_CORE_AGENT_PAGE_AREA_H_

#include <cstddef>
#include <cstdint>
#include <optional>
#include <set>
#include <vector>

#include "base/functional/function_ref.h"

#include "ui/gfx/geometry/size.h"

namespace browser_core {

struct AgentPagePlace {
  std::optional<size_t> window;
  gfx::Size area;
};

AgentPagePlace PlaceAgentPage(const std::vector<gfx::Size>& front_to_back, const gfx::Size& last);

class FollowedScreens {
 public:
  void Follow(uint64_t tab);
  bool Unfollow(uint64_t tab);
  std::vector<uint64_t> Left(base::FunctionRef<bool(uint64_t)> in_agent_space);

 private:
  std::set<uint64_t> tabs_;
};

void AgentPagesSpacesChanged();

}

#endif
