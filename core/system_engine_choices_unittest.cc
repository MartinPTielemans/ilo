#include "browser_core/system_engine_choices.h"

#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

#include "components/prefs/scoped_user_pref_update.h"
#include "components/prefs/testing_pref_service.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core::system_engine {
namespace {

struct Service {
  std::string_view entry;
  std::string_view host;
};
constexpr Service kServices[] = {
    {"disneyplus.com", "www.disneyplus.com"},
    {"hbomax.com", "play.hbomax.com"},
    {"hulu.com", "www.hulu.com"},
    {"max.com", "play.max.com"},
    {"music.apple.com", "music.apple.com"},
    {"netflix.com", "www.netflix.com"},
    {"open.spotify.com", "open.spotify.com"},
    {"paramountplus.com", "www.paramountplus.com"},
    {"peacocktv.com", "www.peacocktv.com"},
    {"primevideo.com", "www.primevideo.com"},
    {"tv.apple.com", "tv.apple.com"},
};

GURL At(std::string_view host) {
  return GURL("https://" + std::string(host) + "/watch");
}

class SystemEngineChoicesTest : public testing::Test {
 protected:
  void SetUp() override { RegisterChoicePrefs(prefs_.registry()); }

  void TurnOff(const GURL& url) {
    choices_.Forget(url);
    choices_.CloseNote(url);
  }

  std::vector<std::tuple<bool, bool, bool>> Others(std::string_view entry) const {
    std::vector<std::tuple<bool, bool, bool>> others;
    for (const Service& each : kServices) {
      if (each.entry != entry) {
        const GURL url = At(each.host);
        others.emplace_back(choices_.Remembered(url), choices_.KeptInChromium(url),
                            choices_.NoteClosed(url));
      }
    }
    return others;
  }

  TestingPrefServiceSimple prefs_;
  Choices choices_{prefs_};
};

TEST_F(SystemEngineChoicesTest, TheTableIsTheShippedList) {
  std::vector<std::string_view> table;
  for (const Service& each : kServices) {
    table.push_back(each.entry);
  }
  EXPECT_EQ(ListedServices(), table);
}

TEST_F(SystemEngineChoicesTest, EachServiceOpensInTheSystemsEngineByItsHosts) {
  for (const Service& each : kServices) {
    SCOPED_TRACE(each.entry);
    for (const std::string& host :
         {std::string(each.host), std::string(each.entry), "www." + std::string(each.entry)}) {
      EXPECT_EQ(choices_.ListedEntry(At(host)), each.entry) << host;
      EXPECT_TRUE(choices_.Remembered(At(host))) << host;
      EXPECT_FALSE(choices_.KeptInChromium(At(host))) << host;
    }
  }
}

TEST_F(SystemEngineChoicesTest, NothingAroundAServiceIsListed) {
  for (std::string_view host :
       {"apple.com", "www.apple.com", "support.apple.com", "spotify.com", "www.spotify.com",
        "notnetflix.com", "netflix.com.example", "music.apple.com.example", "applemusic.com"}) {
    EXPECT_TRUE(choices_.ListedEntry(At(host)).empty()) << host;
    EXPECT_FALSE(choices_.Remembered(At(host))) << host;
  }
  EXPECT_EQ(choices_.ListedEntry(GURL("http://music.apple.com/")), "music.apple.com");
  EXPECT_FALSE(choices_.Remembered(GURL("file:///music.apple.com")));
}

TEST_F(SystemEngineChoicesTest, OffAndOnAreTheSameForEachServiceAndItsAlone) {
  for (const Service& each : kServices) {
    SCOPED_TRACE(each.entry);
    choices_.Clear();
    const GURL url = At(each.host);
    const auto others = Others(each.entry);

    TurnOff(url);
    EXPECT_FALSE(choices_.Remembered(url));
    EXPECT_TRUE(choices_.KeptInChromium(url));
    EXPECT_TRUE(choices_.NoteClosed(url));
    EXPECT_EQ(choices_.KeptSites(), std::vector<std::string>{std::string(each.entry)});
    EXPECT_TRUE(choices_.Sites().empty());
    EXPECT_EQ(Others(each.entry), others);

    ASSERT_TRUE(choices_.Offered(each.entry));
    choices_.Remember(At(each.entry));
    EXPECT_TRUE(choices_.Remembered(url));
    EXPECT_FALSE(choices_.KeptInChromium(url));
    EXPECT_FALSE(choices_.NoteClosed(url));
    EXPECT_TRUE(choices_.KeptSites().empty());
    EXPECT_FALSE(choices_.Offered(each.entry));
    EXPECT_EQ(Others(each.entry), others);
  }
}

TEST_F(SystemEngineChoicesTest, AppleMusicsOffLeavesTheRestOfAppleCom) {
  TurnOff(At("music.apple.com"));
  EXPECT_TRUE(choices_.Remembered(At("tv.apple.com")));
  EXPECT_FALSE(choices_.KeptInChromium(At("tv.apple.com")));
  EXPECT_FALSE(choices_.NoteClosed(At("tv.apple.com")));
  EXPECT_FALSE(choices_.NoteClosed(At("www.apple.com")));
  EXPECT_FALSE(choices_.KeptInChromium(At("www.apple.com")));
  EXPECT_FALSE(choices_.Offered("apple.com"));
  EXPECT_EQ(choices_.KeptSites(), std::vector<std::string>{"music.apple.com"});
}

TEST_F(SystemEngineChoicesTest, AClosedNoteAtAServicesSiteShowsBesideIt) {
  choices_.CloseNote(At("www.apple.com"));
  TurnOff(At("music.apple.com"));
  EXPECT_EQ(choices_.KeptSites(), (std::vector<std::string>{"music.apple.com", "apple.com"}));
  ASSERT_TRUE(choices_.Offered("apple.com"));
  choices_.Remember(At("apple.com"));
  EXPECT_FALSE(choices_.NoteClosed(At("www.apple.com")));
  EXPECT_FALSE(choices_.Remembered(At("music.apple.com")));
  EXPECT_EQ(choices_.KeptSites(), std::vector<std::string>{"music.apple.com"});
}

TEST_F(SystemEngineChoicesTest, AnEarlierOffShowsOnce) {
  ScopedListPrefUpdate(&prefs_, kListedOffPref)->Append("netflix.com");
  ScopedListPrefUpdate(&prefs_, kClosedNotesPref)->Append("netflix.com");
  EXPECT_EQ(choices_.KeptSites(), std::vector<std::string>{"netflix.com"});
  choices_.Remember(At("netflix.com"));
  EXPECT_TRUE(choices_.Remembered(At("www.netflix.com")));
  EXPECT_FALSE(choices_.NoteClosed(At("www.netflix.com")));
  EXPECT_TRUE(choices_.KeptSites().empty());
}

TEST_F(SystemEngineChoicesTest, AKeptSiteAndAServicesOffAreApart) {
  choices_.Remember(At("www.apple.com"));
  TurnOff(At("music.apple.com"));
  EXPECT_FALSE(choices_.Remembered(At("music.apple.com")));
  EXPECT_TRUE(choices_.Remembered(At("www.apple.com")));
  EXPECT_EQ(choices_.Sites(), std::vector<std::string>{"apple.com"});
  EXPECT_EQ(choices_.KeptSites(), std::vector<std::string>{"music.apple.com"});
}

TEST_F(SystemEngineChoicesTest, ForgettingChoicesTakesBackAnOff) {
  for (const Service& each : kServices) {
    SCOPED_TRACE(each.entry);
    const GURL url = At(each.host);
    TurnOff(url);
    choices_.ForgetChoices(url);
    EXPECT_TRUE(choices_.Remembered(url));
    EXPECT_FALSE(choices_.KeptInChromium(url));
  }
  EXPECT_TRUE(choices_.KeptSites().empty());
}

TEST_F(SystemEngineChoicesTest, AnUnlistedSiteIsKeptBySite) {
  const GURL url("https://video.example.com/watch");
  choices_.Remember(url);
  EXPECT_TRUE(choices_.Remembered(GURL("https://www.example.com/")));
  EXPECT_EQ(choices_.Sites(), std::vector<std::string>{"example.com"});
  TurnOff(url);
  EXPECT_FALSE(choices_.Remembered(url));
  EXPECT_TRUE(choices_.KeptInChromium(url));
  EXPECT_EQ(choices_.KeptSites(), std::vector<std::string>{"example.com"});
}

TEST_F(SystemEngineChoicesTest, TheChecksHostIsListedAsAService) {
  Choices test(prefs_, "127.0.0.1");
  EXPECT_EQ(test.ListedEntry(GURL("https://127.0.0.1:8443/")), "127.0.0.1");
  EXPECT_TRUE(choices_.ListedEntry(GURL("https://127.0.0.1:8443/")).empty());
}

}
}
