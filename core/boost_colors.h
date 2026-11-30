#ifndef BROWSER_CORE_BOOST_COLORS_H_
#define BROWSER_CORE_BOOST_COLORS_H_

#include <string>
#include <string_view>

#include "browser_core/public/browser_core.h"

namespace browser_core {

std::string BoostSheet(const bc_boost_colors* colors, std::string_view css);

void BoostSpacesChanged();
void BoostSpaceGone(bc_id space);

}

#endif
