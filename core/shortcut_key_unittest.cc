#include "browser_core/shortcut_key.h"

#include <map>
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
  std::string runs_on[2];
  std::string by_place;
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
    EXPECT_GE(words.size(), 4u) << line;
    if (words.size() < 4) {
      continue;
    }
    TabTableLayout layout{.name = words[0]};
    std::vector<std::pair<std::string, std::string>> shifted;
    std::vector<std::pair<std::string, std::string>> with_command;
    for (size_t i = 1; i + 3 < words.size(); i++) {
      const std::u16string key = base::UTF8ToUTF16(words[i]);
      EXPECT_EQ(key.size(), 6u) << line;
      EXPECT_EQ(key.size() > 1 ? key[1] : u' ', u'=') << line;
      if (key.size() != 6) {
        continue;
      }
      const std::string code = CodeAt(base::UTF16ToUTF8(key.substr(0, 1)));
      EXPECT_FALSE(code.empty()) << line;
      shifted.emplace_back(code, base::UTF16ToUTF8(key.substr(3, 1)));
      with_command.emplace_back(code, base::UTF16ToUTF8(key.substr(4, 1)));
    }
    layout.shifted = LayoutKeys(std::move(shifted));
    layout.with_command = LayoutKeys(std::move(with_command));
    layout.runs_on[0] = words[words.size() - 3];
    layout.runs_on[1] = words[words.size() - 2];
    layout.by_place = words.back() == "none" ? std::string() : words.back();
    layouts.push_back(std::move(layout));
  }
  return layouts;
}

TEST(ShortcutKeyTest, TabKeysRunOnTheKeysTheTabTableSays) {
  const std::vector<TabTableLayout> table = ReadTabTable();
  ASSERT_GE(table.size(), 14u);
  for (const TabTableLayout& line : table) {
    const std::string by_place = TabKeysByPlace(line.shifted, line.with_command);
    EXPECT_EQ(by_place, line.by_place) << line.name;
    for (size_t index = 0; index < 2; index++) {
      const std::string key(1, "[]"[index]);
      const bool named = by_place.find(key) != std::string::npos;
      EXPECT_EQ(TabKeyName(CodeAt(key), by_place), named ? key : std::string()) << line.name;
      if (named) {
        EXPECT_EQ(line.runs_on[index], key) << line.name;
        EXPECT_EQ(ShortcutKeyName("Å", kBracketKey, TabKeyName(CodeAt(key), by_place),
                                  kShiftCommand, true),
                  key)
            << line.name;
      }
      for (const auto& written : line.shifted) {
        if (written.first != CodeAt(key)) {
          EXPECT_NE(TabKeyName(written.first, by_place), key) << line.name << " " << written.first;
        }
      }
    }
  }
}

TEST(ShortcutKeyTest, WithCommandAndShiftOnlyTheTabKeysAreNamedByTheirPlace) {
  EXPECT_EQ(TabKeyName("BracketLeft", "[]"), "[");
  EXPECT_EQ(TabKeyName("BracketRight", "[]"), "]");
  EXPECT_EQ(TabKeyName("BracketLeft", "]"), "");
  EXPECT_EQ(TabKeyName("BracketRight", ""), "");
  for (const char* code : {"Minus", "Digit2", "KeyW", "Slash"}) {
    EXPECT_EQ(TabKeyName(code, "[]"), "") << code;
  }
  EXPECT_EQ(ShortcutKeyName("_", kMinusKey, TabKeyName("Minus", "[]"), kShiftCommand, true), "_");
  EXPECT_EQ(ShortcutKeyName("@", '2', TabKeyName("Digit2", "[]"), kShiftCommand, true), "@");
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

}
}
