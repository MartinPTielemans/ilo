#ifndef BROWSER_CORE_PAGE_EDGE_STRIPS_H_
#define BROWSER_CORE_PAGE_EDGE_STRIPS_H_

#include "ui/gfx/geometry/rect.h"

namespace browser_core {

inline constexpr int kPageEdgeStrip = 3;

enum class EdgeSides { kNone, kLeft, kRight, kBoth };

EdgeSides SidebarEdge(bool little, bool sidebar_right);

gfx::Rect PageWithoutEdgeStrips(const gfx::Rect& page, int width, int strip, EdgeSides sides);

bool InPageEdgeStrip(double x, double width, double strip, EdgeSides sides);

}

#endif
