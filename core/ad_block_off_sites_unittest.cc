#include "browser_core/ad_block_off_sites.h"

#include <utility>

#include "base/values.h"
#include "components/prefs/pref_registry_simple.h"
#include "components/prefs/testing_pref_service.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

constexpr char kExtensions[] = "extensions.settings";
constexpr char kOldList[] = "oghkpboejbohceocapipmnjifoklonij.browser_core_off_sites";

class AdBlockOffSitesTest : public testing::Test {
 protected:
  void SetUp() override {
    RegisterAdBlockOffSitesPrefs(prefs_.registry());
    prefs_.registry()->RegisterDictionaryPref(kExtensions);
    base::DictValue extensions;
    extensions.SetByDottedPath(kOldList, Sites());
    prefs_.SetDict(kExtensions, std::move(extensions));
  }

  const base::ListValue* Old() const {
    return prefs_.GetDict(kExtensions).FindListByDottedPath(kOldList);
  }

  static base::ListValue Sites() {
    return base::ListValue()
        .Append("*://*.example.com/*")
        .Append("*://127.0.0.1/*")
        .Append("*://*.news.example/*");
  }

  const base::ListValue& Kept() const { return prefs_.GetList(kAdBlockOffSitesPref); }

  TestingPrefServiceSimple prefs_;
};

TEST_F(AdBlockOffSitesTest, CarriesTheOldListOverOnceInItsOrder) {
  CarryOverAdBlockOffSites(&prefs_, Old());
  EXPECT_EQ(Kept(), Sites());
  EXPECT_TRUE(prefs_.GetBoolean(kAdBlockOffSitesCarriedPref));
  ASSERT_TRUE(Old());
  EXPECT_EQ(*Old(), Sites());
}

TEST_F(AdBlockOffSitesTest, AnEmptiedListStaysEmpty) {
  CarryOverAdBlockOffSites(&prefs_, Old());
  prefs_.SetList(kAdBlockOffSitesPref, base::ListValue());
  CarryOverAdBlockOffSites(&prefs_, Old());
  EXPECT_TRUE(Kept().empty());
  ASSERT_TRUE(Old());
  EXPECT_EQ(*Old(), Sites());
}

TEST_F(AdBlockOffSitesTest, ALaterOldListIsNotTakenUp) {
  CarryOverAdBlockOffSites(&prefs_, nullptr);
  EXPECT_TRUE(prefs_.GetBoolean(kAdBlockOffSitesCarriedPref));
  CarryOverAdBlockOffSites(&prefs_, Old());
  EXPECT_TRUE(Kept().empty());
}

TEST_F(AdBlockOffSitesTest, TheProfilesOwnListWins) {
  prefs_.SetList(kAdBlockOffSitesPref, base::ListValue().Append("*://*.other.example/*"));
  CarryOverAdBlockOffSites(&prefs_, Old());
  EXPECT_EQ(Kept(), base::ListValue().Append("*://*.other.example/*"));
  ASSERT_TRUE(Old());
  EXPECT_EQ(*Old(), Sites());
}

}
}
