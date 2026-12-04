#ifndef BROWSER_CORE_TOP_BAR_PROBE_RULE_H_
#define BROWSER_CORE_TOP_BAR_PROBE_RULE_H_

#include <array>

namespace browser_core {

inline constexpr float kTopBarProbeY = 14.0f;
inline constexpr std::array<float, 5> kTopBarProbeXOffsets = {-90.0f, -45.0f, 0.0f, 45.0f, 90.0f};

inline constexpr float kTopBarFullWidthRatio = 0.85f;

struct TopBarSample {
  bool is_interactive = false;
};

struct TopBarCandidate {
  float top_px = 0.0f;
  float height_px = 0.0f;
  float width_ratio = 0.0f;
  bool is_header_landmark_or_bar = false;
};

struct TopBarProbeResult {
  bool top_center_occupied = false;
  float header_height_px = 0.0f;

  bool operator==(const TopBarProbeResult&) const = default;
};

using TopBarSamples = std::array<TopBarSample, kTopBarProbeXOffsets.size()>;

TopBarProbeResult DecideTopBar(const TopBarSamples& samples, const TopBarCandidate* candidate);

bool TopBarProbeChanged(TopBarProbeResult* last, const TopBarProbeResult& now);

}

#endif
