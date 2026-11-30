#include "browser_core/arrangement.h"

#include <limits>
#include <string>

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

}
}
