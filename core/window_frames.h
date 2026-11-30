#ifndef BROWSER_CORE_WINDOW_FRAMES_H_
#define BROWSER_CORE_WINDOW_FRAMES_H_

#include <vector>

#include "ui/gfx/geometry/rect.h"

namespace browser_core {

void KeepNormalFrame(std::vector<gfx::Rect>& frames, const gfx::Rect& frame);

gfx::Rect FrameBeforeMaximized(const std::vector<gfx::Rect>& frames, const gfx::Rect& maximized);

}

#endif
