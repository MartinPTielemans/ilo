#include "browser_core/tile_rule.h"

#include <array>
#include <cstddef>
#include <deque>
#include <functional>
#include <map>
#include <string>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using Shown = TileRule::Shown;

const int kViews[2] = {};
const int& kView = kViews[0];
const int& kOtherView = kViews[1];

TEST(TileRule, AnAgentsTabNoWindowShowsBecomesATile) {
  TileRule tiles;
  EXPECT_EQ(tiles.Show(1, &kView, true, false,
                       true),
            Shown::kNew);
  EXPECT_TRUE(tiles.Holds(1));
  EXPECT_FALSE(tiles.Holds(2));
}

TEST(TileRule, ASecondCallInTheSameViewOnlyFramesIt) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kFramed);
  EXPECT_EQ(tiles.End(1), &kView);
}

TEST(TileRule, ACallWithAnotherViewMovesItThere) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.Show(1, &kOtherView, true, false, true), Shown::kMoved);
  EXPECT_EQ(tiles.End(1), &kOtherView);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, RefusalsLeaveTheTabAsItWas) {
  TileRule tiles;
  EXPECT_EQ(tiles.Show(1, &kView, false, false, true), Shown::kUsersTab);
  EXPECT_EQ(tiles.Show(2, &kView, true, true, true), Shown::kWindowShows);
  EXPECT_EQ(tiles.Show(3, nullptr, true, false, true), Shown::kNoView);
  for (uint64_t tab : {1u, 2u, 3u}) {
    EXPECT_FALSE(tiles.Holds(tab));
  }
  tiles.Show(4, &kView, true, false, true);
  EXPECT_EQ(tiles.Show(4, &kOtherView, true, true, true), Shown::kWindowShows);
  EXPECT_EQ(tiles.End(4), &kView);
}

TEST(TileRule, OnlyATileShownToTakeTheWheelTakesIt) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.SetTakesWheel(1, false);
  EXPECT_FALSE(tiles.TakesWheel(1));
  tiles.SetTakesWheel(1, true);
  EXPECT_TRUE(tiles.TakesWheel(1));
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kFramed);
  tiles.SetTakesWheel(1, false);
  EXPECT_FALSE(tiles.TakesWheel(1));
  tiles.SetTakesWheel(2, true);
  EXPECT_FALSE(tiles.TakesWheel(2));
  EXPECT_EQ(tiles.Show(3, &kView, false, false, true), Shown::kUsersTab);
  tiles.SetTakesWheel(3, true);
  EXPECT_FALSE(tiles.TakesWheel(3));
  for (int way = 0; way < 3; way++) {
    tiles.Show(4, &kView, true, false, true);
    tiles.SetTakesWheel(4, true);
    switch (way) {
      case 0:
        tiles.End(4);
        break;
      case 1:
        tiles.ShowInCard(4);
        tiles.Left(4);
        break;
      default:
        tiles.Left(4);
    }
    EXPECT_FALSE(tiles.TakesWheel(4)) << way;
    tiles.Show(4, &kView, true, false, true);
    EXPECT_FALSE(tiles.TakesWheel(4)) << way;
    tiles.End(4);
  }
}

TEST(TileRule, ACardShowingTheTabKeepsIt) {
  TileRule tiles;
  EXPECT_EQ(tiles.ShowInCard(1), nullptr);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kCardShows);
  EXPECT_FALSE(tiles.Holds(1));
  EXPECT_EQ(tiles.End(1), nullptr);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kCardShows);
}

TEST(TileRule, ACardTakesATilesPage) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.ShowInCard(1), &kView);
  EXPECT_FALSE(tiles.Holds(1));
  EXPECT_EQ(tiles.Show(1, &kOtherView, true, false, true), Shown::kCardShows);
}

TEST(TileRule, AWindowOrTheTabClosingLetsTheCardGo) {
  TileRule tiles;
  tiles.ShowInCard(1);
  EXPECT_EQ(tiles.Left(1), nullptr);
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kNew);
  EXPECT_EQ(tiles.Left(1), &kView);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, APlatformWithOnePageAWindowShowsNoTile) {
  TileRule tiles;
  EXPECT_EQ(tiles.Show(1, &kView, true, false, false), Shown::kNoPlatform);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, EndingIsTheWayBackAndHappensOnce) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_EQ(tiles.End(1), &kView);
  EXPECT_EQ(tiles.End(1), nullptr);
  EXPECT_FALSE(tiles.Holds(1));
}

TEST(TileRule, AClosedOrUnknownTabIsAsChromiumHasIt) {
  TileRule tiles;
  EXPECT_FALSE(tiles.Holds(7));
  EXPECT_EQ(tiles.End(7), nullptr);
  tiles.Show(7, &kView, true, false, true);
  tiles.End(7);
  EXPECT_FALSE(tiles.Holds(7));
}

TEST(TileRule, AnEndedTileIsParkedUntilATileHasItsPageAgain) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_FALSE(tiles.Parked(1));
  EXPECT_EQ(tiles.End(1), &kView);
  EXPECT_TRUE(tiles.Parked(1));
  EXPECT_FALSE(tiles.Holds(1));
  EXPECT_TRUE(tiles.InTile(1));
  EXPECT_EQ(tiles.Show(1, &kOtherView, true, false, true), Shown::kNew);
  EXPECT_FALSE(tiles.Parked(1));
}

TEST(TileRule, ACardAWindowOrThePageGoingTakesAParkedPage) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.End(1);
  EXPECT_EQ(tiles.Show(1, &kView, true, true, true), Shown::kWindowShows);
  EXPECT_TRUE(tiles.Parked(1));
  EXPECT_EQ(tiles.Left(1), nullptr);
  EXPECT_FALSE(tiles.Parked(1));
  EXPECT_FALSE(tiles.InTile(1));
  tiles.Show(1, &kView, true, false, true);
  tiles.End(1);
  EXPECT_EQ(tiles.ShowInCard(1), nullptr);
  EXPECT_FALSE(tiles.Parked(1));
}

TEST(TileRule, APageInAWindowsPaneOrATileLiveOrParkedKeepsCrashed) {
  TileRule tiles;
  EXPECT_TRUE(tiles.KeepsCrashed(1, true));
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  EXPECT_FALSE(tiles.KeepsCrashed(2, false));
  tiles.End(1);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
}

TEST(TileRule, TwoDeadTilesStayCrashedWhenOneIsWatched) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.Show(2, &kOtherView, true, false, true);
  tiles.End(2);
  tiles.Show(1, &kOtherView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  EXPECT_TRUE(tiles.KeepsCrashed(2, false));
  tiles.End(1);
  tiles.Show(2, &kView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  EXPECT_TRUE(tiles.KeepsCrashed(2, false));
}

TEST(TileRule, APageNoWindowOrTileHasIsUnloadedIfItDied) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.Show(1, &kOtherView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  tiles.End(1);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
  tiles.Left(1);
  EXPECT_TRUE(tiles.KeepsCrashed(1, true));
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  tiles.End(1);
  tiles.Left(1);
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  tiles.Show(1, &kView, true, false, true);
  tiles.ShowInCard(1);
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
}

TEST(TileRule, APageAWindowLetsGoOfKeepsCrashedOnceATileHasIt) {
  TileRule tiles;
  EXPECT_TRUE(tiles.KeepsCrashed(1, true));
  EXPECT_FALSE(tiles.KeepsCrashed(1, false));
  EXPECT_EQ(tiles.Show(1, &kView, true, false, true), Shown::kNew);
  EXPECT_TRUE(tiles.KeepsCrashed(1, false));
}

TEST(TileRule, OnlyATilesPageIsParked) {
  TileRule tiles;
  EXPECT_EQ(tiles.End(7), nullptr);
  EXPECT_FALSE(tiles.Parked(7));
  tiles.ShowInCard(8);
  EXPECT_EQ(tiles.End(8), nullptr);
  EXPECT_FALSE(tiles.Parked(8));
}

TEST(TileRule, AnAgentsTileHoldsItsTabsDialogLiveAndParked) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_TRUE(tiles.HoldsDialog(1, true, false));
  tiles.End(1);
  EXPECT_TRUE(tiles.HoldsDialog(1, true, false));
}

TEST(TileRule, AHeldTabsTileHoldsNoDialog) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  EXPECT_FALSE(tiles.HoldsDialog(1, true, true));
}

TEST(TileRule, AWindowOrACardThatHasThePageLetsItsDialogGo) {
  TileRule tiles;
  tiles.Show(1, &kView, true, false, true);
  tiles.Left(1);
  EXPECT_FALSE(tiles.HoldsDialog(1, true, false));
  tiles.Show(2, &kView, true, false, true);
  tiles.End(2);
  tiles.ShowInCard(2);
  EXPECT_FALSE(tiles.HoldsDialog(2, true, false));
  EXPECT_FALSE(tiles.HoldsDialog(3, true, false));
}

constexpr uint64_t kTabs[] = {1, 2};

struct Seen {
  int view = 0;
  bool parked = false;
  bool card = false;
  bool wheel = false;
  bool agent = true;
  bool window = false;
  bool held = false;

  auto operator<=>(const Seen&) const = default;
};

struct World {
  TileRule tiles;
  std::array<bool, 2> agent = {true, false};
  std::array<bool, 2> window = {false, false};
  std::array<bool, 2> held = {false, false};
};

const void* ViewAt(int at) {
  return at == 0 ? nullptr : &kViews[at - 1];
}

int AtOf(const void* view) {
  return view == &kView ? 1 : view == &kOtherView ? 2 : view ? 3 : 0;
}

std::array<Seen, 2> SeenIn(const World& world) {
  std::array<Seen, 2> seen;
  for (size_t at = 0; at < 2; ++at) {
    const uint64_t tab = kTabs[at];
    TileRule ended = world.tiles;
    TileRule carded = world.tiles;
    seen[at] = {.view = AtOf(ended.End(tab)),
                .parked = world.tiles.Parked(tab),
                .card = carded.Show(tab, &kView, true, false, true) == Shown::kCardShows,
                .wheel = world.tiles.TakesWheel(tab),
                .agent = world.agent[at],
                .window = world.window[at],
                .held = world.held[at]};
  }
  return seen;
}

struct Step {
  std::string name;
  std::function<void(World&)> take;
};

std::vector<Step> Steps(bool any_arguments) {
  std::vector<Step> steps;
  for (size_t at = 0; at < 2; ++at) {
    const uint64_t tab = kTabs[at];
    const std::string of = " " + std::to_string(tab);
    for (int view = 0; view < 3; ++view) {
      for (int bits = 0; bits < (any_arguments ? 8 : 2); ++bits) {
        steps.push_back({"show" + of + " view " + std::to_string(view) + " bits " +
                             std::to_string(bits),
                         [=](World& world) {
                           const bool platform = (bits & 1) == 0;
                           const bool agent = any_arguments ? (bits & 2) == 0 : world.agent[at];
                           const bool window = any_arguments ? (bits & 4) != 0 : world.window[at];
                           const bool held = world.tiles.Holds(tab);
                           const void* before = TileRule(world.tiles).End(tab);
                           const Shown shown =
                               world.tiles.Show(tab, ViewAt(view), agent, window, platform);
                           const bool taken = shown == Shown::kNew || shown == Shown::kFramed ||
                                              shown == Shown::kMoved;
                           EXPECT_EQ(world.tiles.Holds(tab), taken || held) << of;
                           EXPECT_EQ(shown == Shown::kNew, taken && !held) << of;
                           EXPECT_EQ(shown == Shown::kFramed, taken && before == ViewAt(view))
                               << of;
                           if (taken) {
                             EXPECT_EQ(TileRule(world.tiles).End(tab), ViewAt(view)) << of;
                             EXPECT_FALSE(world.tiles.Parked(tab)) << of;
                           } else {
                             EXPECT_EQ(TileRule(world.tiles).End(tab), before) << of;
                           }
                         }});
      }
    }
    steps.push_back({"end" + of, [=](World& world) {
                       const bool held = world.tiles.Holds(tab);
                       const bool parked = world.tiles.Parked(tab);
                       EXPECT_EQ(world.tiles.End(tab) != nullptr, held) << of;
                       EXPECT_EQ(world.tiles.Parked(tab), held || parked) << of;
                     }});
    steps.push_back({"card" + of, [=](World& world) {
                       const bool held = world.tiles.Holds(tab);
                       EXPECT_EQ(world.tiles.ShowInCard(tab) != nullptr, held) << of;
                     }});
    steps.push_back({"left" + of, [=](World& world) {
                       const bool held = world.tiles.Holds(tab);
                       EXPECT_EQ(world.tiles.Left(tab) != nullptr, held) << of;
                       EXPECT_FALSE(world.tiles.InTile(tab)) << of;
                     }});
    for (bool wheel : {false, true}) {
      steps.push_back({"wheel" + of + (wheel ? " on" : " off"),
                       [=](World& world) { world.tiles.SetTakesWheel(tab, wheel); }});
    }
    if (any_arguments) {
      continue;
    }
    steps.push_back({"window takes" + of, [=](World& world) {
                       world.window[at] = true;
                       world.tiles.Left(tab);
                     }});
    steps.push_back({"window lets go" + of, [=](World& world) { world.window[at] = false; }});
    steps.push_back({"held" + of, [=](World& world) { world.held[at] = !world.held[at]; }});
    steps.push_back({"to the agent" + of, [=](World& world) { world.agent[at] = true; }});
    steps.push_back({"to the user" + of, [=](World& world) {
                       world.agent[at] = false;
                       world.tiles.Left(tab);
                     }});
  }
  return steps;
}

void Holds(const World& world, const std::array<Seen, 2>& seen, bool any_arguments) {
  for (size_t at = 0; at < 2; ++at) {
    const uint64_t tab = kTabs[at];
    const Seen& one = seen[at];
    const bool live = one.view != 0;
    EXPECT_NE(one.view, 3) << tab;
    EXPECT_EQ(world.tiles.Holds(tab), live) << tab;
    EXPECT_EQ(world.tiles.InTile(tab), live || one.parked) << tab;
    EXPECT_FALSE(live && one.parked) << tab;
    EXPECT_FALSE(live && one.card) << tab;
    EXPECT_FALSE(one.parked && one.card) << tab;
    EXPECT_TRUE(!one.wheel || live) << tab;
    for (bool window : {false, true}) {
      EXPECT_EQ(world.tiles.KeepsCrashed(tab, window), window || live || one.parked) << tab;
    }
    for (bool agent : {false, true}) {
      for (bool held : {false, true}) {
        EXPECT_EQ(world.tiles.HoldsDialog(tab, agent, held), agent && !held && (live || one.parked))
            << tab;
      }
    }
    if (any_arguments) {
      continue;
    }
    EXPECT_FALSE(one.window && world.tiles.InTile(tab)) << tab;
    EXPECT_TRUE(one.agent || !world.tiles.InTile(tab)) << tab;
    EXPECT_EQ(world.tiles.KeepsCrashed(tab, one.window), one.window || world.tiles.InTile(tab))
        << tab;
    EXPECT_EQ(world.tiles.HoldsDialog(tab, one.agent, one.held),
              one.agent && !one.held && !one.window && world.tiles.InTile(tab))
        << tab;
  }
}

size_t Explore(bool any_arguments) {
  const std::vector<Step> steps = Steps(any_arguments);
  std::map<std::array<Seen, 2>, bool> reached;
  std::deque<World> next;
  World start;
  reached[SeenIn(start)] = true;
  next.push_back(start);
  while (!next.empty()) {
    const World world = next.front();
    next.pop_front();
    for (const Step& step : steps) {
      World after = world;
      step.take(after);
      const std::array<Seen, 2> seen = SeenIn(after);
      Holds(after, seen, any_arguments);
      if (testing::Test::HasFailure()) {
        ADD_FAILURE() << "after " << step.name;
        return reached.size();
      }
      if (reached.emplace(seen, true).second) {
        next.push_back(after);
      }
    }
  }
  return reached.size();
}

TEST(TileRule, EveryStateAnyCallsReachKeepsATabInOnePlaceAtMost) {
  const size_t states = Explore(true);
  EXPECT_GT(states, 30u);
}

TEST(TileRule, EveryStateTheCoreReachesKeepsAWindowsTabOutOfTiles) {
  const size_t states = Explore(false);
  EXPECT_GT(states, 100u);
}

}
}
