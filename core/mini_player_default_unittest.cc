#include "browser_core/mini_player_default.h"

#include "base/memory/scoped_refptr.h"
#include "base/test/task_environment.h"
#include "components/content_settings/core/browser/host_content_settings_map.h"
#include "components/content_settings/core/common/content_settings.h"
#include "components/content_settings/core/common/content_settings_types.h"
#include "components/sync_preferences/testing_pref_service_syncable.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core {
namespace {

constexpr ContentSettingsType kAutoPip = ContentSettingsType::AUTO_PICTURE_IN_PICTURE;

class MiniPlayerDefaultTest : public testing::Test {
 protected:
  MiniPlayerDefaultTest() {
    HostContentSettingsMap::RegisterProfilePrefs(prefs_.registry());
    map_ = base::MakeRefCounted<HostContentSettingsMap>(
        &prefs_, false, false,
        false, false);
  }
  ~MiniPlayerDefaultTest() override { map_->ShutdownOnUIThread(); }

  ContentSetting For(const GURL& site) { return map_->GetContentSetting(site, site, kAutoPip); }

  base::test::TaskEnvironment task_environment_;
  sync_preferences::TestingPrefServiceSyncable prefs_;
  scoped_refptr<HostContentSettingsMap> map_;
};

TEST_F(MiniPlayerDefaultTest, OnANewSiteFloatsWithNoQuestion) {
  ASSERT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_ASK);
  SetMiniPlayerDefault(*map_, true);
  EXPECT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_ALLOW);
}

TEST_F(MiniPlayerDefaultTest, OnASiteTheUserBlockedStaysBlocked) {
  const GURL blocked("https://blocked.test/");
  map_->SetContentSettingDefaultScope(blocked, blocked, kAutoPip, CONTENT_SETTING_BLOCK);
  SetMiniPlayerDefault(*map_, false);
  SetMiniPlayerDefault(*map_, true);
  EXPECT_EQ(For(blocked), CONTENT_SETTING_BLOCK);
  EXPECT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_ALLOW);
}

TEST_F(MiniPlayerDefaultTest, OffBlocksAllButASiteTheUserAllowed) {
  const GURL allowed("https://allowed.test/");
  map_->SetContentSettingDefaultScope(allowed, allowed, kAutoPip, CONTENT_SETTING_ALLOW);
  SetMiniPlayerDefault(*map_, false);
  EXPECT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_BLOCK);
  EXPECT_EQ(For(allowed), CONTENT_SETTING_ALLOW);
}

}
}
