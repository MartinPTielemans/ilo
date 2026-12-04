#include "browser_core/top_bar_probe_rule.h"

#include <cmath>

namespace browser_core {

namespace {

constexpr float kTopSlack = 4.0f;
constexpr float kReachesBelowPill = 32.0f;
constexpr float kShortest = 36.0f;
constexpr float kTallest = 68.0f;

bool HeaderHeight(float height) {
  return std::isfinite(height) && height >= kShortest && height <= kTallest;
}

}

TopBarProbeResult DecideTopBar(const TopBarSamples& samples, const TopBarCandidate* candidate) {
  for (const TopBarSample& sample : samples) {
    if (sample.is_interactive) {
      return {.top_center_occupied = true};
    }
  }
  if (!candidate || !candidate->is_header_landmark_or_bar ||
      !(candidate->width_ratio >= kTopBarFullWidthRatio) || !(candidate->top_px <= kTopSlack) ||
      !(candidate->top_px + candidate->height_px >= kReachesBelowPill) ||
      !HeaderHeight(candidate->height_px)) {
    return {};
  }
  return {.header_height_px = candidate->height_px};
}

bool TopBarProbeChanged(TopBarProbeResult* last, const TopBarProbeResult& now) {
  if (*last == now) {
    return false;
  }
  *last = now;
  return true;
}

}
