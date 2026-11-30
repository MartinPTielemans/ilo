#include "browser_core/mini_player_default.h"

#include "components/content_settings/core/browser/host_content_settings_map.h"
#include "components/content_settings/core/common/content_settings.h"
#include "components/content_settings/core/common/content_settings_types.h"

namespace browser_core {

void SetMiniPlayerDefault(HostContentSettingsMap& map, bool on) {
  map.SetDefaultContentSetting(ContentSettingsType::AUTO_PICTURE_IN_PICTURE,
                               on ? CONTENT_SETTING_ALLOW : CONTENT_SETTING_BLOCK);
}

}
