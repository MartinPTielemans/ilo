#include "browser_core/arrangement.h"

#include <algorithm>
#include <cstdint>
#include <limits>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "base/strings/string_util.h"
#include "components/sync_preferences/testing_pref_service_syncable.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::arrangement {
namespace {

constexpr char kFile[] = R"({"version": 1, "changes": [
  {"kind": "settle", "name": "The video", "role": "video",
   "target": {"path": "main > video", "fp": {"tag": "video", "landmark": "main"}},
   "before": {"name": "the article", "role": "article",
              "target": {"path": "main > article", "fp": {"tag": "article", "landmark": "main"}}}},
  {"kind": "trade", "name": "Trending", "role": "aside", "target": {"fp": {"tag": "aside", "nth": 1}},
   "with": {"name": "Sign up", "role": "form", "target": {"path": "#signup"}}},
  {"kind": "float", "name": "More like this", "role": "section", "target": {"path": "#more"},
   "at": {"x": 24, "y": 96.5}, "pin": "screen", "width": 320}
]})";

std::string With(std::string_view from, std::string_view to) {
  std::string file = kFile;
  const size_t at = file.find(from);
  EXPECT_NE(at, std::string::npos) << from;
  return at == std::string::npos ? file : file.replace(at, from.size(), to);
}

TEST(ArrangementTest, AFileOfTheSchemaIsReadWhole) {
  const std::optional<base::DictValue> file = Parse(kFile);
  ASSERT_TRUE(file);
  const base::ListValue* changes = file->FindList("changes");
  ASSERT_TRUE(changes);
  ASSERT_EQ(changes->size(), 3u);
  EXPECT_EQ(*(*changes)[0].GetDict().FindStringByDottedPath("before.name"), "the article");
  EXPECT_EQ(*(*changes)[0].GetDict().FindStringByDottedPath("before.target.fp.tag"), "article");
  EXPECT_EQ((*changes)[1].GetDict().FindIntByDottedPath("target.fp.nth"), 1);
  EXPECT_EQ((*changes)[2].GetDict().FindDoubleByDottedPath("at.y"), 96.5);
  EXPECT_EQ(Parse(Write(*file)), file);
}

TEST(ArrangementTest, AnythingTheSchemaDoesntNameRefusesTheFile) {
  const std::string refused[] = {
      With(R"("version": 1)", R"("version": 2)"),
      With(R"("version": 1)", R"("version": "1")"),
      With(R"("kind": "trade")", R"("kind": "script")"),
      With(R"("kind": "trade")", R"("kind": "hide")"),
      With(R"("version": 1,)", R"("version": 1, "css": "body{display:none}",)"),
      With(R"("pin": "screen")", R"j("pin": "screen", "onclick": "alert(1)")j"),
      With(R"("tag": "video",)", R"("tag": "video", "style": "x",)"),
      With(R"("path": "#signup")", R"("path": "#signup", "script": "x")"),
      With(R"("before": {"name": "the article")", R"("after": {"name": "x", "role": "x",
           "target": {"path": "p"}}, "before": {"name": "the article")"),
      With(R"("before": {"name": "the article", "role": "article",
              "target": {"path": "main > article", "fp": {"tag": "article", "landmark": "main"}}})",
           R"("width": 3)"),
      With(R"("with":)", R"("before":)"),
      With(R"("name": "Trending")", R"("name": 7)"),
      With(R"("x": 24)", R"("x": "24")"),
      With(R"("x": 24)", R"("x": 1e300)"),
      With(R"("width": 320)", R"("width": 0)"),
      With(R"("pin": "screen")", R"("pin": "fixed")"),
      With(R"({"path": "#more"})", R"({})"),
      With(R"({"path": "#more"})", R"({"path": ""})"),
      With(R"("tag": "aside")", R"("tag": "a b")"),
      With(R"("tag": "aside")", R"("tag": "<script>")"),
      With(R"("nth": 1)", R"("nth": -1)"),
      With(R"("nth": 1)", R"("nth": 0.5)"),
      With(R"("version": 1,)", R"("version": 1, /* x */)"),
      With(R"("width": 320})", R"("width": 320,})"),
  };
  for (const std::string& file : refused) {
    EXPECT_FALSE(Parse(file)) << file;
  }
}

TEST(ArrangementTest, AHostileFileIsRefusedWholeAndNothingOfItRidesAlong) {
  const std::string markup = R"(</script><script>alert(1)</script><style>*{display:none}</style>)";
  std::string hostile = kFile;
  for (std::string_view field : {"The video", "the article", "main > video", "Trending", "#more"}) {
    base::ReplaceSubstringsAfterOffset(&hostile, 0, field, markup);
  }
  const std::optional<base::DictValue> file = Parse(hostile);
  ASSERT_TRUE(file);
  EXPECT_EQ(*file->FindList("changes")->front().GetDict().FindString("name"), markup);
  EXPECT_EQ(file->size(), 2u);

  std::string many = R"({"version": 1, "changes": [)";
  for (size_t i = 0; i <= kMaxChanges; ++i) {
    many += std::string(i ? "," : "") +
            R"({"kind": "float", "name": "", "role": "div", "target": {"path": "p"},
                "at": {"x": 0, "y": 0}, "pin": "page"})";
  }
  many += "]}";
  ASSERT_LE(many.size(), kMaxBytes);
  EXPECT_FALSE(Parse(many));
  EXPECT_FALSE(Parse(With("Trending", std::string(kMaxString + 1, 'x'))));
  EXPECT_TRUE(Parse(With("Trending", std::string(kMaxString, 'x'))));
  std::string big = With("More like this", std::string(kMaxString, 'x'));
  while (big.size() <= kMaxBytes) {
    big.insert(big.size() - 2, R"(, {"kind": "float", "name": ")" + std::string(kMaxString, 'y') +
                                   R"(", "role": "div", "target": {"path": "p"},
                                   "at": {"x": 0, "y": 0}, "pin": "page"})");
  }
  EXPECT_FALSE(Parse(big));
  EXPECT_FALSE(Parse(With(R"({"path": "#more"})",
                          std::string(500, '[') + std::string(500, ']'))));
  EXPECT_FALSE(Parse(With(R"("tag": "video",)", R"("tag": "video", "text": {"a": {"b": "c"}},)")));
  for (std::string_view junk : {"", "null", "[]", "1", "\"x\"", "{", "\xff\xfe"}) {
    EXPECT_FALSE(Parse(junk)) << junk;
  }
}

class ArrangementRecordTest : public testing::Test {
 protected:
  void SetUp() override { RegisterPrefs(prefs_.registry()); }

  sync_preferences::TestingPrefServiceSyncable prefs_;
};

TEST_F(ArrangementRecordTest, OneNewHereStaysOffUntilTurnedOn) {
  EXPECT_EQ(Check(prefs_, "a.test", kFile), State::kNew);
  ASSERT_TRUE(TurnOn(prefs_, "a.test", kFile));
  EXPECT_EQ(Check(prefs_, "a.test", kFile), State::kOn);
  EXPECT_EQ(Check(prefs_, "b.test", kFile), State::kNew);
}

TEST_F(ArrangementRecordTest, AnyChangedByteTurnsItOff) {
  ASSERT_TRUE(TurnOn(prefs_, "a.test", kFile));
  EXPECT_EQ(Check(prefs_, "a.test", With(R"("x": 24)", R"("x": 25)")), State::kChanged);
  EXPECT_EQ(Check(prefs_, "a.test", std::string(kFile) + "\n"), State::kChanged);
  EXPECT_EQ(Check(prefs_, "a.test", kFile), State::kOn);
}

TEST_F(ArrangementRecordTest, ARefusedFileIsOffAndCantBeTurnedOn) {
  const std::string refused = With(R"("pin": "screen")", R"("pin": "fixed")");
  EXPECT_EQ(Check(prefs_, "a.test", refused), State::kRefused);
  EXPECT_FALSE(TurnOn(prefs_, "a.test", refused));
  EXPECT_EQ(Check(prefs_, "a.test", kFile), State::kNew);
  ASSERT_TRUE(TurnOn(prefs_, "a.test", kFile));
  EXPECT_EQ(Check(prefs_, "a.test", refused), State::kRefused);
}

TEST_F(ArrangementRecordTest, ResetForgetsIt) {
  ASSERT_TRUE(TurnOn(prefs_, "a.test", kFile));
  Forget(prefs_, "a.test");
  EXPECT_EQ(Check(prefs_, "a.test", kFile), State::kNew);
}

TEST_F(ArrangementRecordTest, ASiteThatIsntOneHasNoRecord) {
  for (std::string_view site : {"", "A.test", "a..test", ".a.test", "a.test/", "a test"}) {
    EXPECT_FALSE(TurnOn(prefs_, site, kFile)) << site;
    EXPECT_EQ(Check(prefs_, site, kFile), State::kNew) << site;
  }
}

TEST(ArrangementTest, AMotionValueOutsideItsRangeTakesTheDefault) {
  EXPECT_EQ(Within(0.2, 0.05, 1, 0.3), 0.2);
  EXPECT_EQ(Within(0.05, 0.05, 1, 0.3), 0.05);
  EXPECT_EQ(Within(1, 0.05, 1, 0.3), 1);
  EXPECT_EQ(Within(0, 0.05, 1, 0.3), 0.3);
  EXPECT_EQ(Within(1.01, 0.05, 1, 0.3), 0.3);
  EXPECT_EQ(Within(-1, 0.05, 1, 0.3), 0.3);
  EXPECT_EQ(Within(std::numeric_limits<double>::quiet_NaN(), 0.05, 1, 0.3), 0.3);
  EXPECT_EQ(Within(std::numeric_limits<double>::infinity(), 5, 100, 25), 25);
}

TEST(ArrangementTest, ALiftIsTheElevationsShadow) {
  EXPECT_EQ(Shadow({.rim = 0xffffff1f,
                    .outline = 0x000000b3,
                    .shadow = 0x00000059,
                    .outline_blur = 1,
                    .shadow_y = 8,
                    .shadow_blur = 24}),
            "inset 0 0 0 1px #ffffff1f, 0 0 1px #000000b3, 0 8px 24px #00000059");
  EXPECT_EQ(Shadow({.shadow = 0x00000059, .shadow_y = 1.5, .shadow_blur = 3}),
            "0 1.5px 3px #00000059");
}

TEST(ArrangementTest, ALiftWithNoAlphaDrawsNothing) {
  EXPECT_EQ(Shadow({}), "");
  EXPECT_EQ(Shadow({.rim = 0xffffff00, .outline = 0x00000000, .shadow_y = 8}), "");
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

  bool OneIn(size_t n) { return Below(n) == 0; }

 private:
  uint64_t seed_;
};

std::string Words(Dice& dice, size_t most) {
  static constexpr std::string_view kPieces[] = {
      "a", "Z", "0", " ", "-", ">", "#", ".", "\"", "\\", "/", "<", "\u00e9", "\u20ac",
      "\U0001F600", "\n", "\t", "</script>",
  };
  std::string words;
  for (size_t count = dice.Below(most + 1); count > 0; --count) {
    words += kPieces[dice.Below(std::size(kPieces))];
  }
  return words;
}

base::Value Place(Dice& dice, double low, double high) {
  const double span = high - low;
  switch (dice.Below(3)) {
    case 0:
      return base::Value(static_cast<int>(low + dice.Below(static_cast<size_t>(span) + 1)));
    case 1:
      return base::Value(low + static_cast<double>(dice.Below(1 << 20)) / (1 << 20) * span);
    default:
      return base::Value(dice.OneIn(2) ? low : high);
  }
}

base::DictValue Target(Dice& dice) {
  base::DictValue target;
  const size_t has = 1 + dice.Below(3);
  if (has & 1) {
    target.Set("path", "p" + Words(dice, 6));
  }
  if (has & 2) {
    static constexpr char kTagLetters[] = "abcz09-";
    std::string tag;
    for (size_t length = 1 + dice.Below(8); length > 0; --length) {
      tag += kTagLetters[dice.Below(sizeof(kTagLetters) - 1)];
    }
    base::DictValue fp;
    fp.Set("tag", tag);
    for (std::string_view key :
         {"id", "role", "label", "name", "href", "src", "landmark", "text"}) {
      if (dice.OneIn(3)) {
        fp.Set(key, Words(dice, 6));
      }
    }
    if (dice.OneIn(2)) {
      fp.Set("nth", static_cast<int>(dice.Below(10000)));
    }
    target.Set("fp", std::move(fp));
  }
  return target;
}

base::DictValue Element(Dice& dice) {
  return base::DictValue()
      .Set("name", Words(dice, 8))
      .Set("role", Words(dice, 3))
      .Set("target", Target(dice));
}

base::DictValue Arrangement(Dice& dice, size_t changes) {
  base::ListValue list;
  for (size_t at = 0; at < changes; ++at) {
    base::DictValue change = Element(dice);
    switch (dice.Below(3)) {
      case 0:
        change.Set("kind", "settle");
        change.Set(dice.OneIn(2) ? "before" : "after", Element(dice));
        break;
      case 1:
        change.Set("kind", "trade");
        change.Set("with", Element(dice));
        break;
      default:
        change.Set("kind", "float");
        change.Set("at", base::DictValue()
                             .Set("x", Place(dice, -1e6, 1e6))
                             .Set("y", Place(dice, -1e6, 1e6)));
        change.Set("pin", dice.OneIn(2) ? "page" : "screen");
        if (dice.OneIn(2)) {
          change.Set("width", Place(dice, 1, 1e6));
        }
    }
    list.Append(std::move(change));
  }
  return base::DictValue().Set("version", 1).Set("changes", std::move(list));
}

TEST(ArrangementTest, EveryFileOfTheSchemaReadsBackAsTheSameBytes) {
  Dice dice(1);
  size_t read = 0;
  for (int run = 0; run < 3000; ++run) {
    const base::DictValue made = Arrangement(dice, dice.Below(kMaxChanges + 1));
    const std::string bytes = Write(made);
    ASSERT_LE(bytes.size(), kMaxBytes) << run;
    const std::optional<base::DictValue> file = Parse(bytes);
    ASSERT_TRUE(file) << run << " " << bytes;
    EXPECT_EQ(*file, made) << run << " " << bytes;
    EXPECT_EQ(Write(*file), bytes) << run;
    ++read;
  }
  EXPECT_EQ(read, 3000u);
}

TEST(ArrangementTest, AFileTheBrowserWritesAtTheLimitStaysWithinIt) {
  base::DictValue full;
  {
    Dice dice(2);
    base::ListValue changes;
    for (size_t at = 0; at < kMaxChanges; ++at) {
      changes.Append(base::DictValue()
                         .Set("kind", "float")
                         .Set("name", "")
                         .Set("role", "div")
                         .Set("target", base::DictValue().Set("path", "p"))
                         .Set("at", base::DictValue()
                                        .Set("x", static_cast<int>(dice.Below(1000)))
                                        .Set("y", static_cast<int>(dice.Below(1000))))
                         .Set("pin", "page")
                         .Set("width", 320));
    }
    full = base::DictValue().Set("version", 1).Set("changes", std::move(changes));
  }
  size_t room = kMaxBytes - Write(full).size();
  for (base::Value& change : *full.FindList("changes")) {
    const size_t name = std::min(room, kMaxString);
    change.GetDict().Set("name", std::string(name, 'x'));
    room -= name;
  }
  const std::string bytes = Write(full);
  ASSERT_EQ(bytes.size(), kMaxBytes);
  const std::optional<base::DictValue> file = Parse(bytes);
  ASSERT_TRUE(file);
  EXPECT_LE(Write(*file).size(), kMaxBytes);
  EXPECT_EQ(Parse(Write(*file)), file);
  EXPECT_FALSE(Parse(bytes + " "));
}

TEST(ArrangementTest, TooManyChangesOrTooManyBytesRefuseAFileOfTheSchema) {
  Dice dice(3);
  for (int run = 0; run < 200; ++run) {
    const std::string over = Write(Arrangement(dice, kMaxChanges + 1 + dice.Below(4)));
    ASSERT_LE(over.size(), kMaxBytes) << run;
    EXPECT_FALSE(Parse(over)) << run;
    const std::string bytes = Write(Arrangement(dice, dice.Below(kMaxChanges + 1)));
    const std::string padded = bytes + std::string(kMaxBytes - bytes.size(), ' ');
    EXPECT_TRUE(Parse(padded)) << run;
    EXPECT_FALSE(Parse(padded + "\n")) << run;
  }
}

TEST(ArrangementTest, MangledBytesAreRefusedOrReadAsAFileOfTheSchema) {
  static constexpr std::string_view kSplices[] = {
      "{", "}", "[", "]", ",", ":", "\"", "\\", "0", "-1", "1e400", "null", "true", "\"kind\"",
      "\"float\"", "\"x\":", "\xff", "\xc3", "/*", "{\"a\":{\"b\":{\"c\":{}}}}",
  };
  Dice dice(4);
  size_t kept = 0;
  size_t refused = 0;
  for (int run = 0; run < 20000; ++run) {
    std::string bytes = Write(Arrangement(dice, 1 + dice.Below(4)));
    for (size_t cuts = 1 + dice.Below(4); cuts > 0 && !bytes.empty(); --cuts) {
      const size_t at = dice.Below(bytes.size());
      switch (dice.Below(5)) {
        case 0:
          bytes[at] = static_cast<char>(dice.Below(256));
          break;
        case 1:
          bytes.erase(at, 1 + dice.Below(8));
          break;
        case 2:
          bytes.insert(at, kSplices[dice.Below(std::size(kSplices))]);
          break;
        case 3:
          bytes.insert(at, bytes.substr(dice.Below(bytes.size()), dice.Below(32)));
          break;
        default:
          bytes.resize(at);
      }
    }
    const std::optional<base::DictValue> file = Parse(bytes);
    if (!file) {
      ++refused;
      continue;
    }
    ++kept;
    EXPECT_EQ(file->size(), 2u) << run;
    EXPECT_EQ(file->FindInt("version"), 1) << run;
    const base::ListValue* changes = file->FindList("changes");
    ASSERT_TRUE(changes) << run;
    EXPECT_LE(changes->size(), kMaxChanges) << run;
    const std::string again = Write(*file);
    EXPECT_LE(again.size(), kMaxBytes) << run;
    EXPECT_EQ(Parse(again), file) << run << " " << bytes;
  }
  EXPECT_GT(kept, 0u);
  EXPECT_GT(refused, 0u);
}

}
}
