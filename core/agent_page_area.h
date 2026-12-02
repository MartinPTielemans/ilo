#ifndef BROWSER_CORE_AGENT_PAGE_AREA_H_
#define BROWSER_CORE_AGENT_PAGE_AREA_H_

#include <cstddef>
#include <optional>
#include <vector>

#include "ui/gfx/geometry/size.h"

namespace browser_core {

std::optional<size_t> AgentPageWindow(const std::vector<gfx::Size>& front_to_back);

gfx::Size AgentPageArea(const std::vector<gfx::Size>& front_to_back, const gfx::Size& last);

}

#endif
