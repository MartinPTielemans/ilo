#include "browser_core/shortcut_key.h"

#include <algorithm>
#include <cstdint>
#include <limits>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "base/base_paths.h"
#include "base/files/file_path.h"
#include "base/files/file_util.h"
#include "base/path_service.h"
#include "base/strings/string_split.h"
#include "base/strings/utf_string_conversions.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

constexpr HeldKeys kShift = {.shift = true};
constexpr HeldKeys kControlShift = {.shift = true, .control = true};
constexpr HeldKeys kAltShift = {.shift = true, .alt = true};
constexpr HeldKeys kControlAltShift = {.shift = true, .control = true, .alt = true};
constexpr HeldKeys kControlShiftCommand = {.shift = true, .control = true, .meta = true};
constexpr HeldKeys kShiftCommand = {.shift = true, .meta = true};
constexpr HeldKeys kOption = {.alt = true};
constexpr int kBracketKey = 0xDB;
constexpr int kMinusKey = 0xBD;
constexpr int kProcessKey = 0xE5;

TEST(ShortcutKeyTest, ControlShiftDigitIsNamedByItsPlaceOnTheMac) {
  for (const char* typed : {"\"", "@"}) {
    EXPECT_EQ(ShortcutKeyName(typed, '2', "", kControlShift, true), "2") << typed;
  }
  EXPECT_EQ(ShortcutKeyName("=", '0', "", kControlShift, true), "0");
}

TEST(ShortcutKeyTest, ControlShiftDigitOffTheMacIsWhatItTyped) {
  EXPECT_EQ(ShortcutKeyName("\"", '2', "", kControlShift, false), "\"");
  EXPECT_EQ(ShortcutKeyName("\"", '2', "", kAltShift, false), "2");
}

TEST(ShortcutKeyTest, OtherKeysAreWhatTheyType) {
  EXPECT_EQ(ShortcutKeyName("\"", '2', "", kShift, true), "\"");
  EXPECT_EQ(ShortcutKeyName("\"", '2', "", kControlShiftCommand, true), "\"");
  EXPECT_EQ(ShortcutKeyName("2", '2', "", {}, true), "2");
  EXPECT_EQ(ShortcutKeyName("A", 'A', "", kControlShift, true), "A");
  EXPECT_EQ(ShortcutKeyName("Å", kBracketKey, "", kControlShift, true), "Å");
  EXPECT_EQ(ShortcutKeyName("Process", kProcessKey, "", {}, true), "Process");
  EXPECT_EQ(ShortcutKeyName("Process", kProcessKey, "", kShift, false), "Process");
}

TEST(ShortcutKeyTest, OptionLetterOrDigitIsNamedByItsPlace) {
  EXPECT_EQ(ShortcutKeyName("ˆ", 'I', "", kOption, true), "I");
  EXPECT_EQ(ShortcutKeyName("¡", '1', "", kOption, true), "1");
  EXPECT_EQ(ShortcutKeyName("“", kBracketKey, "", kOption, true), "“");
}

TEST(ShortcutKeyTest, SplitKeysAreHeldAsTheUiHoldsThem) {
  EXPECT_TRUE(SplitKeysHeld(kControlShift, KeysPlatform::kMac));
  EXPECT_TRUE(SplitKeysHeld(kControlAltShift, KeysPlatform::kMac));
  EXPECT_FALSE(SplitKeysHeld(kControlShiftCommand, KeysPlatform::kMac));
  EXPECT_FALSE(SplitKeysHeld(kAltShift, KeysPlatform::kMac));

  EXPECT_TRUE(SplitKeysHeld(kControlShift, KeysPlatform::kWindows));
  EXPECT_TRUE(SplitKeysHeld(kAltShift, KeysPlatform::kWindows));
  EXPECT_FALSE(SplitKeysHeld(kControlAltShift, KeysPlatform::kWindows));
  EXPECT_FALSE(SplitKeysHeld(kControlShiftCommand, KeysPlatform::kWindows));

  EXPECT_TRUE(SplitKeysHeld(kControlShift, KeysPlatform::kLinux));
  EXPECT_TRUE(SplitKeysHeld(kAltShift, KeysPlatform::kLinux));
  EXPECT_TRUE(SplitKeysHeld(kControlAltShift, KeysPlatform::kLinux));

  for (KeysPlatform platform :
       {KeysPlatform::kMac, KeysPlatform::kWindows, KeysPlatform::kLinux}) {
    EXPECT_FALSE(SplitKeysHeld(kShift, platform));
    EXPECT_FALSE(SplitKeysHeld({.control = true}, platform));
    EXPECT_FALSE(SplitKeysHeld(kOption, platform));
  }
}

TEST(ShortcutKeyTest, TabKeysAreHeldAsTheUiHoldsThemOnTheMac) {
  EXPECT_TRUE(TabKeysHeld(kShiftCommand, KeysPlatform::kMac));
  EXPECT_TRUE(TabKeysHeld({.shift = true, .alt = true, .meta = true}, KeysPlatform::kMac));
  EXPECT_FALSE(TabKeysHeld(kControlShiftCommand, KeysPlatform::kMac));
  EXPECT_FALSE(TabKeysHeld({.meta = true}, KeysPlatform::kMac));
  EXPECT_FALSE(TabKeysHeld(kControlShift, KeysPlatform::kMac));
  EXPECT_FALSE(TabKeysHeld(kShiftCommand, KeysPlatform::kWindows));
  EXPECT_FALSE(TabKeysHeld(kShiftCommand, KeysPlatform::kLinux));
}

struct TableLayout {
  std::string name;
  LayoutKeys keys;
  std::vector<std::pair<char, std::string>> runs_on;
};

std::string CodeAt(const std::string& place) {
  static const std::map<std::string, std::string> kCodes = {
      {"[", "BracketLeft"}, {"]", "BracketRight"}, {"-", "Minus"},     {"=", "Equal"},
      {"\\", "Backslash"},  {"/", "Slash"},        {"6", "Digit6"},    {"`", "Backquote"},
      {"§", "IntlBackslash"},
  };
  auto code = kCodes.find(place);
  return code == kCodes.end() ? std::string() : code->second;
}

std::string ReadLayouts(const char* name) {
  base::FilePath root;
  EXPECT_TRUE(base::PathService::Get(base::DIR_SRC_TEST_DATA_ROOT, &root));
  std::string text;
  EXPECT_TRUE(base::ReadFileToString(root.AppendASCII("browser_core").AppendASCII(name), &text));
  return text;
}

std::vector<TableLayout> ReadTable() {
  const std::string text = ReadLayouts("split_keys_layouts.txt");
  std::vector<TableLayout> layouts;
  for (const std::string& line :
       base::SplitString(text, "\n", base::TRIM_WHITESPACE, base::SPLIT_WANT_NONEMPTY)) {
    if (line.starts_with("#")) {
      continue;
    }
    std::vector<std::string> words =
        base::SplitString(line, " ", base::TRIM_WHITESPACE, base::SPLIT_WANT_NONEMPTY);
    TableLayout layout{.name = words[0]};
    std::vector<std::pair<std::string, std::string>> keys;
    std::vector<std::string> targets;
    for (size_t i = 1; i < words.size(); i++) {
      const size_t equals = words[i].find('=', 1);
      if (equals == std::string::npos) {
        targets.push_back(words[i]);
      } else {
        const std::string code = CodeAt(words[i].substr(0, equals));
        EXPECT_FALSE(code.empty()) << line;
        keys.emplace_back(code, words[i].substr(equals + 1));
      }
    }
    EXPECT_EQ(targets.size(), 3u) << line;
    layout.keys = LayoutKeys(std::move(keys));
    for (size_t i = 0; i < targets.size() && i < 3; i++) {
      layout.runs_on.emplace_back("[]-"[i], targets[i]);
    }
    layouts.push_back(std::move(layout));
  }
  return layouts;
}

TEST(ShortcutKeyTest, SplitKeysRunOnTheKeysTheLayoutsTableSays) {
  const std::vector<TableLayout> table = ReadTable();
  ASSERT_GE(table.size(), 6u);
  for (const TableLayout& line : table) {
    const SplitLayout layout(line.keys);
    for (const auto& [split, place] : line.runs_on) {
      const std::string key(1, split);
      for (const auto& [code, base] : line.keys) {
        const bool runs_here = place != "none" && code == CodeAt(place);
        EXPECT_EQ(SplitKeyName(code, layout) == key, runs_here)
            << line.name << " " << key << " at " << code;
      }
      if (place == "none") {
        continue;
      }
      const std::string named = SplitKeyName(CodeAt(place), layout);
      const int windows_key_code = place == "6" ? '6' : kBracketKey;
      EXPECT_EQ(ShortcutKeyName("&", windows_key_code, named, kControlShift, true), key)
          << line.name;
      EXPECT_EQ(ShortcutKeyName("&", windows_key_code, named, kAltShift, false), key)
          << line.name;
    }
  }
}

struct TabTableLayout {
  std::string name;
  LayoutKeys shifted;
  LayoutKeys with_command;
  LayoutKeys with_command_shift;
  TabKeys names;
  std::vector<std::string> codes;
};

std::vector<TabTableLayout> ReadTabTable() {
  const std::string text = ReadLayouts("tab_keys_layouts.txt");
  std::vector<TabTableLayout> layouts;
  for (const std::string& line :
       base::SplitString(text, "\n", base::TRIM_WHITESPACE, base::SPLIT_WANT_NONEMPTY)) {
    if (line.starts_with("#")) {
      continue;
    }
    std::vector<std::string> words =
        base::SplitString(line, " ", base::TRIM_WHITESPACE, base::SPLIT_WANT_NONEMPTY);
    EXPECT_GE(words.size(), 5u) << line;
    if (words.size() < 5) {
      continue;
    }
    TabTableLayout layout{.name = words[0]};
    std::vector<std::pair<std::string, std::string>> layers[3];
    for (size_t i = 1; i + 3 < words.size(); i++) {
      const std::u16string key = base::UTF8ToUTF16(words[i]);
      EXPECT_EQ(key.size(), 5u) << line;
      EXPECT_EQ(key.size() > 1 ? key[1] : u' ', u'=') << line;
      if (key.size() != 5) {
        continue;
      }
      const std::string code = CodeAt(base::UTF16ToUTF8(key.substr(0, 1)));
      EXPECT_FALSE(code.empty()) << line;
      layout.codes.push_back(code);
      for (size_t layer = 0; layer < 3; layer++) {
        layers[layer].emplace_back(code, base::UTF16ToUTF8(key.substr(2 + layer, 1)));
      }
    }
    layout.shifted = LayoutKeys(std::move(layers[0]));
    layout.with_command = LayoutKeys(std::move(layers[1]));
    layout.with_command_shift = LayoutKeys(std::move(layers[2]));
    const std::string& by_place = words.back();
    std::vector<std::pair<std::string, std::string>> names;
    for (size_t index = 0; index < 2; index++) {
      const std::string& places = words[words.size() - 3 + index];
      const char key = "[]"[index];
      const bool placed = by_place != "none" && by_place.find(key) != std::string::npos;
      const std::string name(1, placed ? key : "{}"[index]);
      if (places == "none") {
        continue;
      }
      for (const std::string& place :
           base::SplitString(places, ",", base::TRIM_WHITESPACE, base::SPLIT_WANT_NONEMPTY)) {
        names.emplace_back(CodeAt(place), name);
      }
    }
    layout.names = TabKeys(std::move(names));
    layouts.push_back(std::move(layout));
  }
  return layouts;
}

TEST(ShortcutKeyTest, TabKeysRunOnTheKeysTheTabTableSays) {
  const std::vector<TabTableLayout> table = ReadTabTable();
  ASSERT_GE(table.size(), 19u);
  for (const TabTableLayout& line : table) {
    const TabKeys tabs = TabKeysOn(line.shifted, line.with_command, line.with_command_shift);
    EXPECT_EQ(tabs, line.names) << line.name;
    for (const std::string& code : line.codes) {
      auto name = line.names.find(code);
      const std::string key = name == line.names.end() ? std::string() : name->second;
      EXPECT_EQ(TabKeyName(code, tabs), key) << line.name << " " << code;
      if (!key.empty()) {
        EXPECT_EQ(ShortcutKeyName("Dead", 0, TabKeyName(code, tabs), kShiftCommand, true), key)
            << line.name << " " << code;
      }
    }
  }
}

TEST(ShortcutKeyTest, WithCommandAndShiftOnlyTheTabKeysAreNamedByTheLayout) {
  const TabKeys us({{"BracketLeft", "{"}, {"BracketRight", "}"}});
  const TabKeys danish({{"BracketLeft", "["}, {"BracketRight", "]"}});
  const TabKeys jis({{"BracketRight", "{"}, {"Backslash", "}"}});
  EXPECT_EQ(TabKeyName("BracketLeft", us), "{");
  EXPECT_EQ(TabKeyName("BracketLeft", danish), "[");
  EXPECT_EQ(TabKeyName("BracketRight", jis), "{");
  EXPECT_EQ(TabKeyName("Backslash", jis), "}");
  EXPECT_EQ(TabKeyName("BracketLeft", jis), "");
  EXPECT_EQ(TabKeyName("BracketLeft", TabKeys()), "");
  for (const char* code : {"Minus", "Digit2", "KeyW", "Slash"}) {
    EXPECT_EQ(TabKeyName(code, danish), "") << code;
  }
  EXPECT_EQ(ShortcutKeyName("_", kMinusKey, TabKeyName("Minus", danish), kShiftCommand, true),
            "_");
  EXPECT_EQ(ShortcutKeyName("@", '2', TabKeyName("Digit2", danish), kShiftCommand, true), "@");
  EXPECT_EQ(ShortcutKeyName("\"", '2', "", kShiftCommand, true), "\"");
}

TEST(ShortcutKeyTest, OnlySplitKeysAreNamedByTheirLayout) {
  const SplitLayout danish(
      LayoutKeys({{"BracketLeft", "å"}, {"Slash", "-"}, {"KeyA", "a"}, {"Digit2", "2"}}));
  EXPECT_EQ(SplitKeyName("KeyA", danish), "");
  EXPECT_EQ(SplitKeyName("Digit2", danish), "");
  EXPECT_EQ(ShortcutKeyName("\"", '2', SplitKeyName("Digit2", danish), kControlShift, true), "2");
  const SplitLayout unread;
  EXPECT_EQ(unread.by_place, "");
  for (const char* code : {"BracketLeft", "BracketRight", "Minus"}) {
    EXPECT_EQ(SplitKeyName(code, unread), "") << code;
  }
}

TEST(ShortcutKeyTest, ALayoutChangedBetweenTwoPressesIsSeenOnTheSecond) {
  const LayoutKeys us({{"BracketLeft", "["}, {"BracketRight", "]"}, {"Minus", "-"}});
  const LayoutKeys danish({{"BracketLeft", "å"}, {"BracketRight", "¨"}, {"Slash", "-"}});
  SplitLayoutCache layouts;
  int reads = 0;
  auto read = [&](const LayoutKeys& keys) {
    return [&reads, &keys] {
      reads++;
      return keys;
    };
  };
  EXPECT_EQ(SplitKeyName("Slash", layouts.For("us", read(us))), "");
  EXPECT_EQ(SplitKeyName("Slash", layouts.For("us", read(danish))), "");
  EXPECT_EQ(reads, 1);
  EXPECT_EQ(SplitKeyName("Slash", layouts.For("da", read(danish))), "-");
  EXPECT_EQ(SplitKeyName("BracketLeft", layouts.For("da", read(us))), "[");
  EXPECT_EQ(reads, 2);
  EXPECT_EQ(SplitKeyName("Slash", layouts.For("us", read(us))), "");
  EXPECT_EQ(reads, 3);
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

  size_t Below(size_t n) { return n ? static_cast<size_t>(Next() % n) : 0; }

  template <typename T>
  const T& Pick(const std::vector<T>& from) {
    return from[Below(from.size())];
  }

 private:
  uint64_t seed_;
};

std::vector<HeldKeys> EveryHeld() {
  std::vector<HeldKeys> every;
  for (int bits = 0; bits < 16; ++bits) {
    every.push_back({.shift = (bits & 1) != 0,
                     .control = (bits & 2) != 0,
                     .alt = (bits & 4) != 0,
                     .meta = (bits & 8) != 0});
  }
  return every;
}

const std::vector<std::string>& Codes() {
  static const std::vector<std::string> codes = {
      "BracketLeft", "BracketRight", "Minus", "Equal", "Quote", "Semicolon", "Backslash",
      "Slash", "Digit8", "Digit9", "Digit0", "KeyA", "KeyP", "KeyU", "IntlBackslash", "",
      "bracketleft", "BracketLeft "};
  return codes;
}

std::string Key(Dice& dice) {
  static const std::vector<std::string> keys = {
      "[", "]", "-", "{", "}", "(", ")", "_", "=", "+", "a", "p", "A", "P", "8", "9", "",
      "\xc3\xbc", "\xc3\x9c", "\xc3\xa5", "\xe2\x80\x9c", "[[", "[]", "-]", "\x7f", "\xff",
      std::string(1, '\0'), "\xc3", "\xc2\xab"};
  if (dice.Below(10) == 0) {
    std::string bytes;
    const size_t length = dice.Below(4);
    for (size_t i = 0; i < length; ++i) {
      bytes.push_back(static_cast<char>(dice.Below(256)));
    }
    return bytes;
  }
  return dice.Pick(keys);
}

LayoutKeys Layout(Dice& dice) {
  LayoutKeys layout;
  const size_t size = dice.Below(Codes().size() + 1);
  for (size_t i = 0; i < size; ++i) {
    layout[dice.Pick(Codes())] = Key(dice);
  }
  return layout;
}

bool IsSplit(const std::string& name) {
  return name == "[" || name == "]" || name == "-";
}

TEST(ShortcutKeyTest, NoKeysHeldOnAnyPlatformRunBothTheSplitAndTheTabKeys) {
  size_t split = 0;
  size_t tab = 0;
  for (KeysPlatform platform : {KeysPlatform::kMac, KeysPlatform::kWindows, KeysPlatform::kLinux}) {
    for (const HeldKeys& held : EveryHeld()) {
      const bool splits = SplitKeysHeld(held, platform);
      const bool tabs = TabKeysHeld(held, platform);
      EXPECT_FALSE(splits && tabs);
      EXPECT_TRUE(!splits || held.shift);
      EXPECT_TRUE(!tabs || (held.shift && platform == KeysPlatform::kMac));
      split += splits;
      tab += tabs;
    }
  }
  EXPECT_EQ(split, 2u + 2u + 6u);
  EXPECT_EQ(tab, 2u);
}

TEST(ShortcutKeyTest, AnyKeyCodeIsNamedWhatItTypedOrALetterOrDigitByItsPlace) {
  std::vector<int> codes = {std::numeric_limits<int>::min(), std::numeric_limits<int>::max(),
                            std::numeric_limits<int>::min() + 'A', 'A' + 256, '0' - 256};
  for (int code = -1000; code <= 1000; ++code) {
    codes.push_back(code);
  }
  size_t by_place = 0;
  for (int code : codes) {
    for (const HeldKeys& held : EveryHeld()) {
      for (bool mac : {true, false}) {
        for (const std::string& typed : {std::string(), std::string("x"), std::string("\xc3\xa5")}) {
          for (const std::string& split : {std::string(), std::string("["), std::string("-")}) {
            const std::string name = ShortcutKeyName(typed, code, split, held, mac);
            if (!split.empty()) {
              EXPECT_EQ(name, split);
              continue;
            }
            if (name == typed) {
              continue;
            }
            ++by_place;
            ASSERT_EQ(name.size(), 1u) << code;
            EXPECT_TRUE((code >= 'A' && code <= 'Z') || (code >= '0' && code <= '9')) << code;
            EXPECT_EQ(name[0], code);
            EXPECT_TRUE(held.alt || (mac && held.control && held.shift && !held.meta)) << code;
          }
        }
      }
    }
  }
  EXPECT_GT(by_place, 0u);
}

TEST(ShortcutKeyTest, AnyLayoutNamesOnlySplitKeysAndNeverOneByPlaceThatItTypesElsewhere) {
  size_t by_place = 0;
  size_t own = 0;
  for (uint64_t seed = 1; seed <= 20000; ++seed) {
    Dice dice(seed);
    const LayoutKeys keys = Layout(dice);
    const SplitLayout layout(keys);
    if (keys.empty()) {
      EXPECT_TRUE(layout.by_place.empty());
    }
    std::set<std::string> typed_here;
    for (const auto& [code, key] : keys) {
      typed_here.insert(key);
    }
    for (const std::string& code : Codes()) {
      const std::string name = SplitKeyName(code, layout);
      EXPECT_TRUE(name.empty() || IsSplit(name)) << code << name;
      if (name.empty()) {
        continue;
      }
      auto typed = keys.find(code);
      if (typed != keys.end() && typed->second == name) {
        ++own;
        continue;
      }
      ++by_place;
      EXPECT_FALSE(typed_here.contains(name)) << code << name;
      EXPECT_TRUE(typed == keys.end() || !IsSplit(typed->second)) << code << name;
      EXPECT_TRUE((name == "[" && code == "BracketLeft") || (name == "]" && code == "BracketRight") ||
                  (name == "-" && code == "Minus"))
          << code << name;
    }
  }
  EXPECT_GT(by_place, 1000u);
  EXPECT_GT(own, 1000u);
}

TEST(ShortcutKeyTest, ALayoutIsReadAgainOnlyWhenItChanges) {
  Dice dice(7);
  SplitLayoutCache cache;
  std::optional<std::string> last;
  int reads = 0;
  int changes = 0;
  for (int i = 0; i < 5000; ++i) {
    const std::string id = dice.Pick(std::vector<std::string>{"us", "de", "fr", "", "us "});
    const LayoutKeys keys = Layout(dice);
    changes += last != id;
    const SplitLayout& layout = cache.For(id, [&] {
      ++reads;
      return keys;
    });
    if (last != id) {
      EXPECT_EQ(layout.keys, keys);
      EXPECT_EQ(layout.by_place, SplitLayout(keys).by_place);
    }
    last = id;
  }
  EXPECT_EQ(reads, changes);
}

TEST(ShortcutKeyTest, AnyLayoutNamesTabKeysOnlyOffLettersAndEachKeyForOneWayAtMost) {
  size_t named = 0;
  for (uint64_t seed = 1; seed <= 20000; ++seed) {
    Dice dice(seed);
    const LayoutKeys shifted = Layout(dice);
    const LayoutKeys with_command = Layout(dice);
    const LayoutKeys with_command_shift = Layout(dice);
    const TabKeys tabs = TabKeysOn(shifted, with_command, with_command_shift);
    std::map<std::string, std::set<std::string>> codes_of;
    for (const auto& [code, name] : tabs) {
      EXPECT_TRUE(name == "{" || name == "}" || name == "[" || name == "]") << code << name;
      EXPECT_EQ(TabKeyName(code, tabs), name);
      codes_of[name].insert(code);
      auto command = with_command.find(code);
      const bool letter = command != with_command.end() && !command->second.empty() &&
                          std::ranges::all_of(command->second,
                                              [](char c) { return c >= 'a' && c <= 'z'; });
      EXPECT_FALSE(letter) << code << name;
      ++named;
    }
    EXPECT_FALSE(codes_of.contains("{") && codes_of.contains("["));
    EXPECT_FALSE(codes_of.contains("}") && codes_of.contains("]"));
    for (const std::string& bare : {std::string("["), std::string("]")}) {
      auto at = codes_of.find(bare);
      if (at != codes_of.end()) {
        EXPECT_EQ(at->second, std::set<std::string>{bare == "[" ? "BracketLeft" : "BracketRight"});
      }
    }
    for (const std::string& code : Codes()) {
      if (!tabs.contains(code)) {
        EXPECT_EQ(TabKeyName(code, tabs), "");
      }
    }
  }
  EXPECT_GT(named, 1000u);
}

}
}
