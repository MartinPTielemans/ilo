#include "browser_core/top_bar_probe_rule.h"

#include <limits>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

constexpr TopBarSamples kOpen = {};
constexpr TopBarProbeResult kNothing = {};
constexpr TopBarProbeResult kOccupied = {.top_center_occupied = true};

constexpr TopBarCandidate kGitHubBar = {
    .top_px = 0.0f, .height_px = 48.0f, .width_ratio = 1.0f, .is_header_landmark_or_bar = true};

TopBarSamples PressableAt(size_t index) {
  TopBarSamples samples = {};
  samples[index].is_interactive = true;
  return samples;
}

TEST(TopBarProbeRuleTest, AnOpenBarGivesItsHeight) {
  EXPECT_EQ(DecideTopBar(kOpen, &kGitHubBar),
            (TopBarProbeResult{.top_center_occupied = false, .header_height_px = 48.0f}));
}

TEST(TopBarProbeRuleTest, AnythingToPressAtAnyPointTucksThePill) {
  for (size_t index = 0; index < kTopBarProbeXOffsets.size(); ++index) {
    EXPECT_EQ(DecideTopBar(PressableAt(index), &kGitHubBar), kOccupied) << index;
    EXPECT_EQ(DecideTopBar(PressableAt(index), nullptr), kOccupied) << index;
  }
}

TEST(TopBarProbeRuleTest, NoCandidateIsNoHeader) {
  EXPECT_EQ(DecideTopBar(kOpen, nullptr), kNothing);
}

TEST(TopBarProbeRuleTest, AHeroTallerThanABarIsNoHeader) {
  TopBarCandidate hero = kGitHubBar;
  hero.height_px = 68.0f;
  EXPECT_EQ(DecideTopBar(kOpen, &hero).header_height_px, 68.0f);
  hero.height_px = 68.5f;
  EXPECT_EQ(DecideTopBar(kOpen, &hero), kNothing);
  hero.height_px = 480.0f;
  EXPECT_EQ(DecideTopBar(kOpen, &hero), kNothing);
}

TEST(TopBarProbeRuleTest, AStripTooShortForThePillIsNoHeader) {
  TopBarCandidate strip = kGitHubBar;
  strip.height_px = 36.0f;
  EXPECT_EQ(DecideTopBar(kOpen, &strip).header_height_px, 36.0f);
  strip.height_px = 35.5f;
  EXPECT_EQ(DecideTopBar(kOpen, &strip), kNothing);
}

TEST(TopBarProbeRuleTest, AHeaderScrolledAwayIsNoHeader) {
  TopBarCandidate scrolled = kGitHubBar;
  scrolled.top_px = -30.0f;
  EXPECT_EQ(DecideTopBar(kOpen, &scrolled), kNothing);
  scrolled.top_px = -16.0f;
  EXPECT_EQ(DecideTopBar(kOpen, &scrolled).header_height_px, 48.0f);
}

TEST(TopBarProbeRuleTest, ABarBelowTheTopIsNoHeader) {
  TopBarCandidate lower = kGitHubBar;
  lower.top_px = 4.0f;
  EXPECT_EQ(DecideTopBar(kOpen, &lower).header_height_px, 48.0f);
  lower.top_px = 4.5f;
  EXPECT_EQ(DecideTopBar(kOpen, &lower), kNothing);
}

TEST(TopBarProbeRuleTest, ANarrowBoxIsNoHeader) {
  TopBarCandidate narrow = kGitHubBar;
  narrow.width_ratio = 0.85f;
  EXPECT_EQ(DecideTopBar(kOpen, &narrow).header_height_px, 48.0f);
  narrow.width_ratio = 0.84f;
  EXPECT_EQ(DecideTopBar(kOpen, &narrow), kNothing);
}

TEST(TopBarProbeRuleTest, AFullWidthBoxThatIsNoBarIsNoHeader) {
  TopBarCandidate content = kGitHubBar;
  content.is_header_landmark_or_bar = false;
  EXPECT_EQ(DecideTopBar(kOpen, &content), kNothing);
}

TEST(TopBarProbeRuleTest, NonsenseGeometryIsNoHeader) {
  TopBarCandidate broken = kGitHubBar;
  broken.height_px = std::numeric_limits<float>::quiet_NaN();
  EXPECT_EQ(DecideTopBar(kOpen, &broken), kNothing);
  broken = kGitHubBar;
  broken.top_px = std::numeric_limits<float>::quiet_NaN();
  EXPECT_EQ(DecideTopBar(kOpen, &broken), kNothing);
  broken = kGitHubBar;
  broken.width_ratio = std::numeric_limits<float>::quiet_NaN();
  EXPECT_EQ(DecideTopBar(kOpen, &broken), kNothing);
}

TEST(TopBarProbeRuleTest, OnlyAChangeIsPassedOn) {
  TopBarProbeResult last;
  EXPECT_FALSE(TopBarProbeChanged(&last, kNothing));
  EXPECT_TRUE(TopBarProbeChanged(&last, DecideTopBar(kOpen, &kGitHubBar)));
  EXPECT_EQ(last.header_height_px, 48.0f);
  EXPECT_FALSE(TopBarProbeChanged(&last, DecideTopBar(kOpen, &kGitHubBar)));
  EXPECT_TRUE(TopBarProbeChanged(&last, DecideTopBar(PressableAt(2), &kGitHubBar)));
  EXPECT_FALSE(TopBarProbeChanged(&last, DecideTopBar(PressableAt(0), &kGitHubBar)));
  EXPECT_TRUE(TopBarProbeChanged(&last, kNothing));
  EXPECT_EQ(last, kNothing);
}

}
}
