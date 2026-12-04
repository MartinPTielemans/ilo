#include "browser_core/closed_rule.h"

#include <algorithm>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/uuid.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::closed_rule {
namespace {

const base::Time kStart = base::Time::FromSecondsSinceUnixEpoch(1'800'000'000);

Closed Tab(uint64_t id, int minute, bool by_user, std::string profile = "Default") {
  return {.id = id, .at = kStart + base::Minutes(minute), .profile = profile, .by_user = by_user};
}

Closed Window(uint64_t id, int minute, std::string profile = "Default") {
  return {.id = id,
          .window = true,
          .at = kStart + base::Minutes(minute),
          .profile = profile,
          .by_user = true};
}

uint64_t NextId(const std::vector<Closed>& newest_first, const std::string& profile = "Default") {
  std::optional<size_t> next = Next(newest_first, profile);
  return next ? newest_first[*next].id : 0;
}

TEST(ClosedRule, AfterTheTimerTakesATabTheUsersCloseComesBack) {
  const std::vector<Closed> archive = {Tab(2, 10, false), Tab(1, 5, true)};
  EXPECT_EQ(NextId(archive), 1u);
  EXPECT_EQ(archive.size(), 2u);
}

TEST(ClosedRule, AClosedWindowComesBackWhenItClosedLast) {
  const std::vector<Closed> tabs = {Tab(1, 5, true)};
  const std::vector<Closed> windows = {Window(7, 9)};
  const std::vector<Closed> merged = Merged(tabs, windows);
  ASSERT_EQ(merged.size(), 2u);
  EXPECT_EQ(NextId(merged), 7u);
  EXPECT_TRUE(merged[*Next(merged, "Default")].window);
  EXPECT_EQ(NextId(Merged(tabs, {})), 1u);
}

TEST(ClosedRule, AWindowsTabsArchivedAsItClosedComeAfterIt) {
  const std::vector<Closed> merged = Merged({Tab(1, 9, true)}, {Window(7, 9)});
  EXPECT_EQ(merged[0].id, 1u);
  EXPECT_EQ(merged[1].id, 7u);
}

TEST(ClosedRule, AfterARelaunchTheLastTabClosedBeforeTheQuitComesBack) {
  const std::vector<Closed> before = {Tab(3, 12, false), Tab(2, 11, true), Tab(1, 10, true)};
  base::ListValue saved;
  for (const Closed& closed : before) {
    base::DictValue dict;
    dict.Set("archived", closed.at.InMillisecondsFSinceUnixEpoch());
    Save(closed, dict);
    saved.Append(std::move(dict));
  }
  std::optional<std::string> json = base::WriteJson(saved);
  ASSERT_TRUE(json);
  std::optional<base::Value> read = base::JSONReader::Read(*json, base::JSON_PARSE_RFC);
  ASSERT_TRUE(read && read->is_list());
  std::vector<Closed> after;
  uint64_t id = 100;
  for (const base::Value& value : read->GetList()) {
    Closed& closed = after.emplace_back();
    closed.id = id++;
    closed.at = base::Time::FromMillisecondsSinceUnixEpoch(*value.GetDict().FindDouble("archived"));
    Load(value.GetDict(), closed);
  }
  ASSERT_EQ(after.size(), 3u);
  EXPECT_FALSE(after[0].by_user);
  EXPECT_EQ(after[1].profile, "Default");
  EXPECT_EQ(NextId(after), 101u);
}

TEST(ClosedRule, OneSavedBeforeWhoClosedItWasKeptIsLeftAlone) {
  base::DictValue old;
  old.Set("archived", kStart.InMillisecondsFSinceUnixEpoch());
  Closed closed;
  Load(old, closed);
  EXPECT_FALSE(closed.by_user);
  EXPECT_FALSE(Next({closed}, "").has_value());
}

TEST(ClosedRule, ThirtyClosedTabsComeBackOneByOne) {
  std::vector<Closed> archive;
  for (int minute = 30; minute >= 1; --minute) {
    archive.push_back(Tab(minute, minute, true));
  }
  for (uint64_t expected = 30; expected >= 1; --expected) {
    std::optional<size_t> next = Next(archive, "Default");
    ASSERT_TRUE(next) << "nothing came back after " << 30 - expected << " tabs";
    EXPECT_EQ(archive[*next].id, expected);
    archive.erase(archive.begin() + *next);
  }
  EXPECT_FALSE(Next(archive, "Default").has_value());
}

TEST(ClosedRule, TheTimersTabsStayInTheArchiveAndNeverComeBack) {
  std::vector<Closed> archive = {Tab(3, 3, false), Tab(2, 2, true), Tab(1, 1, false)};
  archive.erase(archive.begin() + *Next(archive, "Default"));
  EXPECT_FALSE(Next(archive, "Default").has_value());
  ASSERT_EQ(archive.size(), 2u);
  EXPECT_EQ(archive[0].id, 3u);
  EXPECT_EQ(archive[1].id, 1u);
}

TEST(ClosedRule, ATabDeletedInTheLibraryLeavesTheListAndItsUndoPutsItBack) {
  std::vector<Closed> archive = {Tab(2, 2, true), Tab(1, 1, true)};
  const Closed deleted = archive.front();
  archive.erase(archive.begin());
  EXPECT_EQ(NextId(archive), 1u);
  archive.insert(archive.begin(), deleted);
  EXPECT_EQ(NextId(archive), 2u);
}

TEST(ClosedRule, TheListFollowsTheWindowsProfile) {
  const std::vector<Closed> archive = {Tab(2, 2, true, "Profile 1"), Tab(1, 1, true)};
  EXPECT_EQ(NextId(archive, "Default"), 1u);
  EXPECT_EQ(NextId(archive, "Profile 1"), 2u);
  EXPECT_EQ(NextId(archive, "Profile 2"), 0u);
}

TEST(ClosedRule, TheTwentySixthCloseDropsTheOldestsHistoryAndKeepsItsPage) {
  std::vector<Closed> archive;
  for (int minute = 26; minute >= 1; --minute) {
    archive.push_back(Tab(minute, minute, true));
    archive.push_back(Tab(100 + minute, minute, false));
  }
  const std::vector<uint64_t> with_history = WithHistory(archive);
  EXPECT_EQ(with_history.size(), kWithHistory);
  EXPECT_FALSE(std::ranges::contains(with_history, 1u)) << "the oldest kept its history";
  EXPECT_TRUE(std::ranges::contains(with_history, 2u));
  EXPECT_TRUE(std::ranges::contains(with_history, 26u));
  for (size_t reopened = 0; reopened < kWithHistory; ++reopened) {
    archive.erase(archive.begin() + *Next(archive, "Default"));
  }
  EXPECT_EQ(NextId(archive), 1u);
}

TEST(ClosedRule, AClosedWindowsRecordOutlastsARelaunch) {
  const ClosedWindow closed{.id = 7,
                            .closed = kStart,
                            .bounds = gfx::Rect(40, 60, 1200, 800),
                            .maximized = true,
                            .fullscreen = true,
                            .sidebar_width = 260,
                            .space = base::Uuid::GenerateRandomV4(),
                            .tab = base::Uuid::GenerateRandomV4(),
                            .profile = "Profile 1"};
  std::optional<std::string> json = base::WriteJson(SaveWindow(closed));
  ASSERT_TRUE(json);
  std::optional<base::Value> read = base::JSONReader::Read(*json, base::JSON_PARSE_RFC);
  ASSERT_TRUE(read && read->is_dict());
  std::optional<ClosedWindow> back = LoadWindow(read->GetDict());
  ASSERT_TRUE(back);
  EXPECT_EQ(back->id, 0u);
  EXPECT_EQ(back->closed, kStart);
  EXPECT_EQ(back->bounds, closed.bounds);
  EXPECT_TRUE(back->maximized);
  EXPECT_TRUE(back->fullscreen);
  EXPECT_EQ(back->sidebar_width, 260.0);
  EXPECT_EQ(back->space, closed.space);
  EXPECT_EQ(back->tab, closed.tab);
  EXPECT_EQ(back->profile, "Profile 1");
  base::DictValue spaceless = SaveWindow(closed);
  ASSERT_TRUE(spaceless.Remove("space"));
  EXPECT_FALSE(LoadWindow(spaceless));
}

class Dice {
 public:
  explicit Dice(uint64_t seed) : seed_(seed) {}

  uint64_t Next() {
    uint64_t z = (seed_ += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return z ^ (z >> 31);
  }

  size_t Below(size_t n) { return static_cast<size_t>(Next() % n); }

  bool Coin() { return Below(2) != 0; }

 private:
  uint64_t seed_;
};

std::vector<Closed> NewestFirst(Dice& dice, bool window, uint64_t& id) {
  std::vector<Closed> closed;
  int minute = 0;
  for (size_t count = dice.Below(40); count > 0; --count) {
    minute -= static_cast<int>(dice.Below(3));
    closed.push_back({.id = ++id,
                      .window = window,
                      .at = kStart + base::Minutes(minute),
                      .profile = dice.Coin() ? "Default" : "Profile 1",
                      .by_user = window || dice.Below(4) != 0});
  }
  return closed;
}

TEST(ClosedRule, EveryCloseComesBackNewestFirstAndATabBeforeAWindowClosedWithIt) {
  for (uint64_t seed = 0; seed < 5000; ++seed) {
    Dice dice(seed);
    uint64_t id = 0;
    const std::vector<Closed> tabs = NewestFirst(dice, false, id);
    const std::vector<Closed> windows = NewestFirst(dice, true, id);
    const std::vector<Closed> merged = Merged(tabs, windows);
    ASSERT_EQ(merged.size(), tabs.size() + windows.size());
    std::vector<uint64_t> ids;
    for (const Closed& closed : merged) {
      ids.push_back(closed.id);
    }
    std::ranges::sort(ids);
    for (size_t at = 0; at < ids.size(); ++at) {
      ASSERT_EQ(ids[at], at + 1) << seed;
    }
    for (size_t at = 1; at < merged.size(); ++at) {
      const Closed& newer = merged[at - 1];
      const Closed& older = merged[at];
      ASSERT_GE(newer.at, older.at) << seed;
      if (newer.at == older.at) {
        ASSERT_TRUE(!newer.window || older.window) << seed;
        if (newer.window == older.window) {
          ASSERT_LT(newer.id, older.id) << seed;
        }
      }
    }
    for (const std::string profile : {"Default", "Profile 1", "Profile 2"}) {
      const auto mine = std::ranges::find_if(merged, [&](const Closed& closed) {
        return closed.by_user && closed.profile == profile;
      });
      const std::optional<size_t> next = Next(merged, profile);
      ASSERT_EQ(next.has_value(), mine != merged.end()) << seed;
      if (next) {
        ASSERT_EQ(*next, static_cast<size_t>(mine - merged.begin())) << seed;
      }
    }
    std::vector<uint64_t> kept;
    for (const Closed& closed : merged) {
      if (closed.by_user && kept.size() < kWithHistory) {
        kept.push_back(closed.id);
      }
    }
    ASSERT_EQ(WithHistory(merged), kept) << seed;
  }
}

TEST(ClosedRule, WhoClosedItAndItsProfileOutlastARelaunchAndNothingElseIsSaved) {
  for (uint64_t seed = 0; seed < 2000; ++seed) {
    Dice dice(seed);
    const Closed closed{.id = dice.Next(),
                        .window = dice.Coin(),
                        .at = kStart + base::Minutes(static_cast<int>(dice.Below(100))),
                        .profile = dice.Coin() ? std::string() : "Profile " +
                                                                    std::to_string(dice.Below(9)),
                        .by_user = dice.Coin()};
    base::DictValue dict;
    Save(closed, dict);
    EXPECT_EQ(dict.size(), (closed.by_user ? 1u : 0u) + (closed.profile.empty() ? 0u : 1u));
    Closed back{.id = 9, .profile = "stale", .by_user = !closed.by_user};
    Load(dict, back);
    EXPECT_EQ(back.by_user, closed.by_user);
    EXPECT_EQ(back.profile, closed.profile);
    EXPECT_EQ(back.id, 9u);
  }
}

base::Uuid Made(Dice& dice) {
  static constexpr char kHex[] = "0123456789abcdef";
  std::string text;
  for (const size_t run : {8, 4, 4, 4, 12}) {
    if (!text.empty()) {
      text += '-';
    }
    for (size_t each = 0; each < run; ++each) {
      text += kHex[dice.Below(16)];
    }
  }
  text[14] = '4';
  text[19] = kHex[8 + dice.Below(4)];
  return base::Uuid::ParseLowercase(text);
}

TEST(ClosedRule, EveryClosedWindowsRecordComesBackAsItWasSaved) {
  for (uint64_t seed = 0; seed < 5000; ++seed) {
    Dice dice(seed);
    const int big = dice.Below(8) == 0 ? 1 << 30 : 4000;
    const auto any = [&](int most) { return static_cast<int>(dice.Below(most)); };
    const ClosedWindow closed{
        .id = dice.Next(),
        .closed = kStart + base::Milliseconds(static_cast<int64_t>(dice.Below(1u << 30))),
        .bounds = dice.Below(4) ? gfx::Rect(any(big) - big / 2, any(big) - big / 2, any(big),
                                            any(big))
                                : gfx::Rect(),
        .maximized = dice.Coin(),
        .fullscreen = dice.Coin(),
        .sidebar_width = dice.Coin() ? static_cast<double>(dice.Below(1000)) / 4 : 0,
        .space = Made(dice),
        .tab = dice.Coin() ? Made(dice) : base::Uuid(),
        .profile = dice.Coin() ? std::string() : "Profile " + std::to_string(dice.Below(9))};
    std::optional<std::string> json = base::WriteJson(SaveWindow(closed));
    ASSERT_TRUE(json) << seed;
    std::optional<base::Value> read = base::JSONReader::Read(*json, base::JSON_PARSE_RFC);
    ASSERT_TRUE(read && read->is_dict()) << seed;
    std::optional<ClosedWindow> back = LoadWindow(read->GetDict());
    ASSERT_TRUE(back) << seed;
    EXPECT_EQ(back->id, 0u) << seed;
    EXPECT_EQ(back->closed, closed.closed) << seed;
    EXPECT_EQ(back->bounds, closed.bounds.IsEmpty() ? gfx::Rect() : closed.bounds) << seed;
    EXPECT_EQ(back->maximized, closed.maximized) << seed;
    EXPECT_EQ(back->fullscreen, closed.fullscreen) << seed;
    EXPECT_EQ(back->sidebar_width, closed.sidebar_width) << seed;
    EXPECT_EQ(back->space, closed.space) << seed;
    EXPECT_EQ(back->tab, closed.tab) << seed;
    EXPECT_EQ(back->profile, closed.profile) << seed;
  }
}

TEST(ClosedRule, ARecordOfAnyShapeLoadsOrIsRefusedWithoutHarm) {
  const std::vector<base::Value> values = [] {
    std::vector<base::Value> made;
    made.emplace_back();
    made.emplace_back(true);
    made.emplace_back(0);
    made.emplace_back(-1);
    made.emplace_back(2147483647);
    made.emplace_back(1.5);
    made.emplace_back(-1e300);
    made.emplace_back(1e300);
    made.emplace_back("");
    made.emplace_back("not-a-uuid");
    made.emplace_back("6BA7B810-9DAD-41D1-80B4-00C04FD430C8");
    made.emplace_back("6ba7b810-9dad-41d1-80b4-00c04fd430c8");
    made.emplace_back(base::ListValue());
    made.emplace_back(base::ListValue().Append(1).Append(2).Append(3).Append(4));
    made.emplace_back(
        base::ListValue().Append(-2147483647 - 1).Append(2147483647).Append(2147483647).Append(-5));
    made.emplace_back(base::ListValue().Append(1).Append(2.5).Append(3).Append(4));
    made.emplace_back(base::ListValue().Append(1).Append(2).Append(3));
    made.emplace_back(base::DictValue());
    return made;
  }();
  static const char* const kKeys[] = {"closed",     "space",   "tab",       "bounds",
                                      "sidebar_width", "fullscreen", "maximized", "profile",
                                      "reopens"};
  size_t loaded = 0;
  for (uint64_t seed = 0; seed < 20000; ++seed) {
    Dice dice(seed);
    base::DictValue dict;
    for (const char* key : kKeys) {
      if (dice.Below(3)) {
        dict.Set(key, values[dice.Below(values.size())].Clone());
      }
    }
    const std::optional<ClosedWindow> window = LoadWindow(dict);
    ASSERT_EQ(window.has_value(), dict.FindString("space") && dict.FindDouble("closed")) << seed;
    if (!window) {
      continue;
    }
    ++loaded;
    EXPECT_GE(window->bounds.width(), 0);
    EXPECT_GE(window->bounds.height(), 0);
    EXPECT_EQ(window->space.is_valid(),
              base::Uuid::ParseLowercase(*dict.FindString("space")).is_valid());
  }
  EXPECT_GT(loaded, 500u);
}

}
}
