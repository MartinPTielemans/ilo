#include "browser_core/typing_keys.h"

#include <algorithm>
#include <cstdint>
#include <iterator>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "base/strings/strcat.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "base/third_party/icu/icu_utf.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

std::vector<std::string> Events(const std::vector<base::DictValue>& keys) {
  std::vector<std::string> events;
  for (const base::DictValue& key : keys) {
    const std::string* type = key.FindString("type");
    const std::string* typed = key.FindString("text");
    events.push_back((type ? *type : "") + " " + (typed ? *typed : ""));
  }
  return events;
}

std::vector<std::string> Events(const std::u16string& text) {
  return Events(TypingKeys(text));
}

std::u16string Inserted(const std::u16string& text) {
  std::u16string inserted;
  for (const base::DictValue& key : TypingKeys(text)) {
    const std::string* type = key.FindString("type");
    const std::string* typed = key.FindString("text");
    if (type && typed && *type != "keyUp") {
      inserted += *typed == "\r" ? u"\n" : base::UTF8ToUTF16(*typed);
    }
  }
  return inserted;
}

TEST(TypingKeysTest, ACharacterIsAKeyDownAndUp) {
  EXPECT_EQ(Events(u"a1"), (std::vector<std::string>{"keyDown a", "keyUp a", "keyDown 1",
                                                     "keyUp 1"}));
  const std::vector<base::DictValue> keys = TypingKeys(u"A");
  EXPECT_EQ(*keys[0].FindString("code"), "KeyA");
  EXPECT_EQ(keys[0].FindInt("windowsVirtualKeyCode"), 65);
  EXPECT_EQ(keys[0].FindInt("modifiers"), 8);
  EXPECT_EQ(TypingKeys(u"7")[0].FindInt("windowsVirtualKeyCode"), 55);
}

TEST(TypingKeysTest, ALineBreakIsTextWithItsNeighbour) {
  EXPECT_EQ(Events(u"a\nb"),
            (std::vector<std::string>{"char a\n", "keyDown b", "keyUp b"}));
  EXPECT_EQ(Events(u"\nb"), (std::vector<std::string>{"char \nb"}));
  EXPECT_EQ(Events(u"a\n"), (std::vector<std::string>{"char a\n"}));
  for (const std::u16string text :
       {u"line one\nline two\n\nline four", u"a\n\n\n\n\nb", u"\n\n\nx", u"😀\n\n", u"x\n\n\n"}) {
    EXPECT_EQ(Inserted(text), text);
    for (const base::DictValue& key : TypingKeys(text)) {
      const std::string* typed = key.FindString("text");
      if (typed->find('\n') == std::string::npos) {
        continue;
      }
      EXPECT_EQ(*key.FindString("type"), "char") << *typed;
      EXPECT_GE(base::UTF8ToUTF16(*typed).size(), 2u) << *typed;
      EXPECT_LE(base::UTF8ToUTF16(*typed).size(), 3u) << *typed;
    }
  }
  EXPECT_EQ(Events(u"\n"), (std::vector<std::string>{"char \r"}));
}

TEST(TypingKeysTest, TextThatIsntOneKeyArrivesExact) {
  for (const std::u16string text : {u"😀", u"👩‍👩‍👧", u"日本語のテキスト", u"é", u"漢字\n😀"}) {
    EXPECT_EQ(Inserted(text), text);
  }
  EXPECT_EQ(Events(u"😀"), (std::vector<std::string>{"keyDown 😀", "keyUp 😀"}));
}

TEST(TypingKeysTest, AFieldsLineBreaksAreAllOneKind) {
  EXPECT_EQ(Events(FieldKeys("a\r\nb\rc\nd", false)), Events(u"a\nb\nc\nd"));
}

TEST(TypingKeysTest, AnInputsTextHasNoLineBreaks) {
  EXPECT_EQ(Events(FieldKeys("a\r\nb\rc\nd", true)), Events(u"abcd"));
  EXPECT_EQ(Events(FieldKeys("2026-11-25", true)), Events(u"2026-11-25"));
}

TEST(TypingKeysTest, NoTextDeletesWhatTheFieldHolds) {
  const std::pair<const char*, bool> nothing[] = {{"", false}, {"", true}, {"\r\n\n", true}};
  for (const auto& [text, one_line] : nothing) {
    const std::vector<base::DictValue> keys = FieldKeys(text, one_line);
    EXPECT_EQ(Events(keys), (std::vector<std::string>{"rawKeyDown ", "keyUp "})) << text;
    for (const base::DictValue& key : keys) {
      EXPECT_EQ(*key.FindString("key"), "Delete");
      EXPECT_EQ(key.FindInt("windowsVirtualKeyCode"), 46);
    }
  }
}

TEST(TypingKeysTest, ATabIsItsKeypressAndOtherControlCharactersGo) {
  EXPECT_EQ(Events(u"a\tb"),
            (std::vector<std::string>{"keyDown a", "keyUp a", "char \t", "keyDown b", "keyUp b"}));
  EXPECT_EQ(Inserted(u"a\x01" u"b"), u"ab");
}

TEST(TypingKeysTest, ALineBreakBesideTextIsNeverAnEnterPress) {
  for (const std::u16string text : {u"a\x01\n", u"x\t\n", u"\nb\n", u"\n\x01" u"b"}) {
    for (const base::DictValue& key : TypingKeys(text)) {
      EXPECT_NE(*key.FindString("key"), "Enter") << base::UTF16ToUTF8(text);
    }
  }
  EXPECT_EQ(Inserted(u"\n\x01" u"b"), u"\nb");
  EXPECT_EQ(Inserted(u"\nb\n"), u"\nb\n");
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

 private:
  uint64_t seed_;
};

std::u16string Kept(const std::u16string& text) {
  std::u16string kept;
  for (char16_t each : text) {
    if (each >= u' ' || each == u'\n' || each == u'\t') {
      kept += each;
    }
  }
  return kept;
}

std::u16string Rolled(Dice& dice) {
  static const std::u16string kPieces[] = {u"a", u"Z", u"7", u" ",      u"\n",  u"\n",
                                           u"\t", u"\x01", u"\x1b", u"é", u"日", u"😀"};
  std::u16string text;
  for (size_t length = dice.Below(10); length > 0; --length) {
    text += kPieces[dice.Below(std::size(kPieces))];
  }
  return text;
}

TEST(TypingKeysTest, AnyTextArrivesAsItIsLessItsControlCharacters) {
  for (uint64_t seed = 0; seed < 40000; ++seed) {
    Dice dice(seed);
    const std::u16string text = Rolled(dice);
    const std::vector<base::DictValue> keys = TypingKeys(text);
    EXPECT_EQ(Inserted(text), Kept(text)) << seed;
    size_t enters = 0;
    for (size_t at = 0; at < keys.size(); ++at) {
      const std::string type = *keys[at].FindString("type");
      const std::string* key = keys[at].FindString("key");
      const std::string* typed = keys[at].FindString("text");
      ASSERT_TRUE(key && typed) << seed;
      if (*key == "Enter") {
        ++enters;
      }
      if (type == "keyDown") {
        ASSERT_LT(at + 1, keys.size()) << seed;
        EXPECT_EQ(*keys[at + 1].FindString("type"), "keyUp") << seed;
        EXPECT_EQ(*keys[at + 1].FindString("key"), *key) << seed;
        EXPECT_EQ(typed->find_first_of("\r\n\t"), std::string::npos) << seed;
        ++at;
        continue;
      }
      EXPECT_EQ(type, "char") << seed;
      const std::u16string piece = base::UTF8ToUTF16(*typed);
      if (*typed != "\r" && piece.find(u'\n') != std::u16string::npos) {
        EXPECT_GE(piece.size(), 2u) << seed;
        EXPECT_LE(piece.size(), 3u) << seed;
      }
    }
    if (std::ranges::none_of(text, [](char16_t each) { return CBU16_IS_SURROGATE(each); })) {
      EXPECT_EQ(enters, Kept(text) == u"\n" ? 1u : 0u) << seed;
    }
  }
}

TEST(TypingKeysTest, AFieldGetsItsTextWithOneKindOfLineBreakOrNone) {
  static const std::string kPieces[] = {"a", "\r\n", "\r", "\n", "\t", "\x02", "é", "😀"};
  for (uint64_t seed = 0; seed < 20000; ++seed) {
    Dice dice(seed);
    std::string text;
    for (size_t length = dice.Below(8); length > 0; --length) {
      text += kPieces[dice.Below(std::size(kPieces))];
    }
    for (const bool one_line : {false, true}) {
      std::u16string expected = base::UTF8ToUTF16(text);
      base::ReplaceSubstringsAfterOffset(&expected, 0, u"\r\n", u"\n");
      std::ranges::replace(expected, u'\r', u'\n');
      if (one_line) {
        std::erase(expected, u'\n');
      }
      const std::vector<base::DictValue> keys = FieldKeys(text, one_line);
      if (expected.empty()) {
        EXPECT_EQ(Events(keys), (std::vector<std::string>{"rawKeyDown ", "keyUp "})) << seed;
        continue;
      }
      EXPECT_EQ(Events(keys), Events(expected)) << seed;
      EXPECT_EQ(Inserted(expected), Kept(expected)) << seed;
    }
  }
}

std::vector<std::string> Segments(const std::vector<std::string_view>& names) {
  std::vector<std::string> segments;
  for (std::string_view name : names) {
    segments.push_back(base::StrCat({"-webkit-datetime-edit-", name, "-field"}));
  }
  return segments;
}

using Pressed = std::vector<std::string>;

std::optional<Pressed> Typed(std::string_view type,
                             std::string_view text,
                             const std::vector<std::string_view>& names) {
  std::optional<std::vector<std::vector<base::DictValue>>> keys =
      DateFieldKeys(type, text, Segments(names));
  if (!keys) {
    return std::nullopt;
  }
  Pressed pressed;
  for (const std::vector<base::DictValue>& segment : *keys) {
    std::string each;
    int down = 0;
    for (const base::DictValue& key : segment) {
      const std::string* kind = key.FindString("type");
      const std::string* typed = key.FindString("text");
      const std::string* name = key.FindString("key");
      if (kind && *kind == "keyUp") {
        --down;
      } else if (kind && *kind == "rawKeyDown" && name) {
        ++down;
        each += "[" + *name + "]";
      } else if (typed) {
        ++down;
        each += *typed;
      }
    }
    EXPECT_EQ(down, 0) << each;
    pressed.push_back(each);
  }
  return pressed;
}

TEST(DateFieldKeysTest, ADateGoesInTheOrderItsSegmentsShow) {
  EXPECT_EQ(Typed("date", "2026-11-25", {"month", "day", "year"}),
            (Pressed{"11", "25", "2026"}));
  EXPECT_EQ(Typed("date", "2026-11-25", {"day", "month", "year"}),
            (Pressed{"25", "11", "2026"}));
  EXPECT_EQ(Typed("date", "2026-02-05", {"year", "month", "day"}), (Pressed{"2026", "02", "05"}));
  EXPECT_EQ(Typed("date", "2024-02-29", {"month", "day", "year"}), (Pressed{"02", "29", "2024"}));
  EXPECT_EQ(Typed("date", "10000-01-01", {"month", "day", "year"}),
            (Pressed{"01", "01", "10000"}));
}

TEST(DateFieldKeysTest, ATimeGoesInItsSegmentsWithSecondsWhereTheFieldHasThem) {
  EXPECT_EQ(Typed("time", "14:30", {"hour", "minute"}), (Pressed{"14", "30"}));
  EXPECT_EQ(Typed("time", "00:05", {"hour", "minute"}), (Pressed{"00", "05"}));
  EXPECT_EQ(Typed("time", "14:30:05", {"hour", "minute", "second"}),
            (Pressed{"14", "30", "05"}));
  EXPECT_EQ(Typed("time", "14:30:05.25", {"hour", "minute", "second", "millisecond"}),
            (Pressed{"14", "30", "05", "250"}));
  EXPECT_EQ(Typed("time", "14:30:05.007", {"hour", "minute", "second", "millisecond"}),
            (Pressed{"14", "30", "05", "007"}));
}

TEST(DateFieldKeysTest, ATwelveHourTimeTypesItsHourAndStepsToAmOrPm) {
  const std::string am = "[Backspace][ArrowUp]";
  const std::string pm = "[Backspace][ArrowUp][ArrowUp]";
  EXPECT_EQ(Typed("time", "14:30", {"hour", "minute", "ampm"}), (Pressed{"02", "30", pm}));
  EXPECT_EQ(Typed("time", "00:05", {"hour", "minute", "ampm"}), (Pressed{"12", "05", am}));
  EXPECT_EQ(Typed("time", "12:00", {"hour", "minute", "ampm"}), (Pressed{"12", "00", pm}));
  EXPECT_EQ(Typed("time", "11:59", {"hour", "minute", "ampm"}), (Pressed{"11", "59", am}));
  EXPECT_EQ(Typed("time", "09:15", {"ampm", "hour", "minute"}), (Pressed{am, "09", "15"}));
}

TEST(DateFieldKeysTest, ADateAndTimeAMonthAndAWeekGoInTheirSegments) {
  EXPECT_EQ(Typed("datetime-local", "2026-11-25T09:05",
                  {"month", "day", "year", "hour", "minute", "ampm"}),
            (Pressed{"11", "25", "2026", "09", "05", "[Backspace][ArrowUp]"}));
  EXPECT_EQ(Typed("datetime-local", "2026-11-25T21:05", {"day", "month", "year", "hour", "minute"}),
            (Pressed{"25", "11", "2026", "21", "05"}));
  EXPECT_EQ(Typed("month", "2026-11", {"month", "year"}), (Pressed{"11", "2026"}));
  EXPECT_EQ(Typed("week", "2026-W08", {"week", "year"}), (Pressed{"08", "2026"}));
  EXPECT_EQ(Typed("week", "2026-W53", {"week", "year"}), (Pressed{"53", "2026"}));
  EXPECT_EQ(Typed("week", "2025-W53", {"week", "year"}), std::nullopt);
}

TEST(DateFieldKeysTest, AWrongFormIsTypedAsKeys) {
  const std::vector<std::string_view> date = {"month", "day", "year"};
  for (std::string_view text : {"11/25/2026", "25 November 2026", "2026-11-31", "2025-02-29",
                                "2026-2-5", "2026-11-25 ", "26-11-25", "14:30", ""}) {
    EXPECT_EQ(Typed("date", text, date), std::nullopt) << text;
  }
  for (std::string_view text : {"2:30 PM", "24:00", "14:60", "14:30:5", "14:30:05.1234"}) {
    EXPECT_EQ(Typed("time", text, {"hour", "minute", "second", "millisecond"}), std::nullopt)
        << text;
  }
  EXPECT_EQ(Typed("datetime-local", "2026-11-25 09:05", {"month", "day", "year", "hour", "minute"}),
            std::nullopt);
  EXPECT_EQ(Typed("time", "14:30:05", {"hour", "minute"}), std::nullopt);
  EXPECT_EQ(Typed("time", "14:30", {"hour", "minute", "second"}), std::nullopt);
  EXPECT_EQ(Typed("month", "2026-11-25", {"month", "year"}), std::nullopt);
  EXPECT_EQ(Typed("text", "2026-11-25", date), std::nullopt);
  EXPECT_EQ(Typed("", "2026-11-25", date), std::nullopt);
}

TEST(DateFieldKeysTest, AnOrderThatCantBeReadIsTypedAsKeys) {
  EXPECT_EQ(Typed("date", "2026-11-25", {}), std::nullopt);
  EXPECT_EQ(Typed("date", "2026-11-25", {"month", "day"}), std::nullopt);
  EXPECT_EQ(Typed("date", "2026-11-25", {"month", "day", "year", "week"}), std::nullopt);
  EXPECT_EQ(Typed("date", "2026-11-25", {"month", "day", "day"}), std::nullopt);
  EXPECT_EQ(Typed("date", "2026-11-25", {"month", "day", "era"}), std::nullopt);
  EXPECT_EQ(Typed("month", "2026-11", {"month", "year", "ampm"}), std::nullopt);
  EXPECT_FALSE(DateFieldKeys("date", "2026-11-25", {"month", "day", "year"}));
  EXPECT_FALSE(DateFieldKeys("date", "2026-11-25",
                             {"-webkit-datetime-edit-month-field",
                              "-webkit-datetime-edit-fields-wrapper",
                              "-webkit-datetime-edit-year-field"}));
}

int64_t DaysFromCivil(int64_t year, int month, int day) {
  year -= month <= 2;
  const int64_t era = (year >= 0 ? year : year - 399) / 400;
  const int64_t of_era = year - era * 400;
  const int64_t of_year = (153 * (month + (month > 2 ? -3 : 9)) + 2) / 5 + day - 1;
  const int64_t of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
  return era * 146097 + of_cycle - 719468;
}

int DaysIn(int year, int month) {
  return static_cast<int>(DaysFromCivil(month == 12 ? year + 1 : year, month % 12 + 1, 1) -
                          DaysFromCivil(year, month, 1));
}

bool LongIsoYear(int year) {
  const int64_t thursday = 4;
  const auto weekday = [](int64_t days) { return ((days + thursday) % 7 + 7) % 7; };
  const int64_t first = weekday(DaysFromCivil(year, 1, 1));
  const bool leap = DaysIn(year, 2) == 29;
  return first == 4 || (leap && first == 3);
}

std::string Padded(int value, int width) {
  std::string digits = base::NumberToString(value);
  return std::string(digits.size() < static_cast<size_t>(width) ? width - digits.size() : 0, '0') +
         digits;
}

TEST(DateFieldKeysTest, EveryDayOfEveryMonthIsTypedInItsSegmentsAndNoOtherDayIs) {
  std::vector<int> years;
  for (int year = 1; year <= 30; ++year) {
    years.push_back(year);
  }
  for (int year = 1580; year <= 2110; ++year) {
    years.push_back(year);
  }
  for (int year : {9999, 10000, 99999, 100000, 199999, 200000, 275759, 275760}) {
    years.push_back(year);
  }
  Dice dice(7);
  for (int extra = 0; extra < 200; ++extra) {
    years.push_back(1 + static_cast<int>(dice.Below(275760)));
  }
  size_t typed = 0;
  for (int year : years) {
    for (int month = 1; month <= 12; ++month) {
      for (int day = 0; day <= 32; ++day) {
        const std::string text = Padded(year, 4) + "-" + Padded(month, 2) + "-" + Padded(day, 2);
        const bool valid = day >= 1 && day <= DaysIn(year, month);
        const std::optional<Pressed> pressed = Typed("date", text, {"day", "year", "month"});
        ASSERT_EQ(pressed.has_value(), valid) << text;
        if (pressed) {
          ++typed;
          EXPECT_EQ(*pressed, (Pressed{Padded(day, 2), Padded(year, 4), Padded(month, 2)}))
              << text;
        }
      }
      const std::string month_text = Padded(year, 4) + "-" + Padded(month, 2);
      EXPECT_EQ(Typed("month", month_text, {"month", "year"}),
                (Pressed{Padded(month, 2), Padded(year, 4)}))
          << month_text;
    }
  }
  EXPECT_GT(typed, years.size() * 365);
  EXPECT_EQ(Typed("date", "275761-01-01", {"day", "year", "month"}), std::nullopt);
  EXPECT_EQ(Typed("date", "0000-01-01", {"day", "year", "month"}), std::nullopt);
  EXPECT_EQ(Typed("date", "1234567-01-01", {"day", "year", "month"}), std::nullopt);
}

TEST(DateFieldKeysTest, AYearHasAFiftyThirdWeekExactlyWhenItsIsoCalendarDoes) {
  std::vector<int> years;
  for (int year = 1; year <= 20; ++year) {
    years.push_back(year);
  }
  for (int year = 1599; year <= 1604; ++year) {
    years.push_back(year);
  }
  for (int year = 2000; year < 2400; ++year) {
    years.push_back(year);
  }
  for (int year = 9998; year <= 10002; ++year) {
    years.push_back(year);
  }
  for (int year = 275755; year <= 275760; ++year) {
    years.push_back(year);
  }
  size_t cycle_long = 0;
  for (int year : years) {
    const std::string year_text = Padded(year, 4);
    const bool long_year = LongIsoYear(year);
    if (year >= 2000 && year < 2400) {
      cycle_long += long_year;
    }
    const std::optional<std::vector<std::vector<base::DictValue>>> last =
        DateFieldKeys("week", year_text + "-W53", Segments({"week", "year"}));
    ASSERT_EQ(last.has_value(), long_year) << year;
    ASSERT_TRUE(DateFieldKeys("week", year_text + "-W52", Segments({"week", "year"})))
        << year;
    ASSERT_FALSE(DateFieldKeys("week", year_text + "-W54", Segments({"week", "year"}))) << year;
    ASSERT_FALSE(DateFieldKeys("week", year_text + "-W00", Segments({"week", "year"}))) << year;
  }
  EXPECT_EQ(cycle_long, 71u);
}

TEST(DateFieldKeysTest, EveryTimeComesBackFromItsSegmentsOnEitherClock) {
  const std::string am = "[Backspace][ArrowUp]";
  const std::string pm = "[Backspace][ArrowUp][ArrowUp]";
  for (int hour = 0; hour <= 24; ++hour) {
    for (int minute = 0; minute <= 60; ++minute) {
      const std::string text = Padded(hour, 2) + ":" + Padded(minute, 2);
      const bool valid = hour < 24 && minute < 60;
      const std::optional<Pressed> twenty_four = Typed("time", text, {"hour", "minute"});
      const std::optional<Pressed> twelve = Typed("time", text, {"ampm", "minute", "hour"});
      ASSERT_EQ(twenty_four.has_value(), valid) << text;
      ASSERT_EQ(twelve.has_value(), valid) << text;
      if (!valid) {
        continue;
      }
      EXPECT_EQ(*twenty_four, (Pressed{Padded(hour, 2), Padded(minute, 2)})) << text;
      ASSERT_EQ(twelve->size(), 3u) << text;
      EXPECT_EQ((*twelve)[0], hour < 12 ? am : pm) << text;
      EXPECT_EQ((*twelve)[1], Padded(minute, 2)) << text;
      int on_the_clock = 0;
      ASSERT_TRUE(base::StringToInt((*twelve)[2], &on_the_clock)) << text;
      EXPECT_GE(on_the_clock, 1) << text;
      EXPECT_LE(on_the_clock, 12) << text;
      EXPECT_EQ(on_the_clock % 12 + (hour < 12 ? 0 : 12), hour) << text;
      for (int second : {0, 59, 60}) {
        const std::string with_seconds = text + ":" + Padded(second, 2);
        const std::optional<Pressed> pressed =
            Typed("time", with_seconds, {"hour", "minute", "second"});
        EXPECT_EQ(pressed.has_value(), second < 60) << with_seconds;
      }
    }
  }
  for (const auto& [fraction, millisecond] :
       std::vector<std::pair<std::string, std::string>>{
           {"5", "500"}, {"05", "050"}, {"005", "005"}, {"999", "999"}, {"0", "000"}}) {
    EXPECT_EQ(Typed("time", "23:59:59." + fraction, {"hour", "minute", "second", "millisecond"}),
              (Pressed{"23", "59", "59", millisecond}))
        << fraction;
  }
}

TEST(DateFieldKeysTest, WhatIsTypedIsAlwaysAValueTheFieldWouldTakeAsWritten) {
  static const char kPieces[] = "0123456789-:.TW";
  const std::pair<const char*, std::vector<std::string_view>> kTypes[] = {
      {"date", {"year", "month", "day"}},
      {"time", {"hour", "minute"}},
      {"time", {"hour", "minute", "second", "millisecond"}},
      {"datetime-local", {"year", "month", "day", "hour", "minute"}},
      {"month", {"year", "month"}},
      {"week", {"year", "week"}}};
  size_t accepted = 0;
  for (uint64_t seed = 0; seed < 15000; ++seed) {
    Dice dice(seed);
    const auto& [type, names] = kTypes[dice.Below(std::size(kTypes))];
    std::string text;
    const std::string_view shapes[] = {"0000-00-00", "00:00", "00:00:00.000", "0000-00-00T00:00",
                                       "0000-00", "0000-W00"};
    std::string shape(shapes[dice.Below(std::size(shapes))]);
    for (char& each : shape) {
      if (dice.Below(12) == 0) {
        each = kPieces[dice.Below(sizeof(kPieces) - 1)];
      } else if (each == '0') {
        each = static_cast<char>('0' + dice.Below(10));
      }
    }
    if (dice.Below(10) == 0) {
      shape.insert(dice.Below(shape.size() + 1), 1, kPieces[dice.Below(sizeof(kPieces) - 1)]);
    }
    text = shape;
    const std::optional<Pressed> pressed = Typed(type, text, names);
    if (!pressed) {
      continue;
    }
    ++accepted;
    std::string written;
    std::map<std::string_view, std::string> by_name;
    size_t at = 0;
    for (std::string_view name : names) {
      by_name[name] = (*pressed)[at++];
    }
    const std::string_view kind = type;
    if (kind == "date" || kind == "datetime-local" || kind == "month") {
      written = by_name["year"] + "-" + by_name["month"];
      if (kind != "month") {
        written += "-" + by_name["day"];
        int year = 0;
        int month = 0;
        int day = 0;
        ASSERT_TRUE(base::StringToInt(by_name["year"], &year));
        ASSERT_TRUE(base::StringToInt(by_name["month"], &month));
        ASSERT_TRUE(base::StringToInt(by_name["day"], &day));
        EXPECT_LE(day, DaysIn(year, month)) << text;
      }
      if (kind == "datetime-local") {
        written += "T" + by_name["hour"] + ":" + by_name["minute"];
      }
    } else if (kind == "week") {
      written = by_name["year"] + "-W" + by_name["week"];
    } else {
      written = by_name["hour"] + ":" + by_name["minute"];
      if (by_name.contains("second")) {
        written += ":" + by_name["second"] + "." + by_name["millisecond"];
        while (text.size() < written.size() && written.back() == '0') {
          written.pop_back();
        }
      }
    }
    std::string as_written = text;
    if (const size_t year_end = as_written.find('-'); year_end != std::string::npos) {
      const size_t zeros = std::min(year_end - std::min<size_t>(year_end, 4),
                                    as_written.find_first_not_of('0'));
      as_written.erase(0, zeros);
    }
    EXPECT_EQ(written, as_written) << type << " " << text;
  }
  EXPECT_GT(accepted, 200u);
}

TEST(TypingKeysTest, SurrogatePairBetweenNewlinesDoesNotPressEnter) {
  const std::vector<base::DictValue> keys = TypingKeys(u"\n\U0001F600\nabc");
  for (const base::DictValue& key : keys) {
    const std::string* named = key.FindString("key");
    EXPECT_FALSE(named && *named == "Enter");
  }
}

}
}
