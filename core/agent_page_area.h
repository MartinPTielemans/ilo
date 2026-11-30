#ifndef BROWSER_CORE_AGENT_PAGE_AREA_H_
#define BROWSER_CORE_AGENT_PAGE_AREA_H_

#include <vector>

#include "ui/gfx/geometry/size.h"

namespace browser_core {

gfx::Size AgentPageArea(const std::vector<gfx::Size>& front_to_back, const gfx::Size& last);

}

#endif
