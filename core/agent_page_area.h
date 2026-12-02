#ifndef BROWSER_CORE_AGENT_PAGE_AREA_H_
#define BROWSER_CORE_AGENT_PAGE_AREA_H_

#include <cstddef>
#include <optional>
#include <vector>

#include "ui/gfx/geometry/size.h"

namespace browser_core {

struct AgentPagePlace {
  std::optional<size_t> window;
  gfx::Size area;
};

AgentPagePlace PlaceAgentPage(const std::vector<gfx::Size>& front_to_back, const gfx::Size& last);

void AgentPagesSpacesChanged();

}

#endif
