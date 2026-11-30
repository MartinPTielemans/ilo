#ifndef BROWSER_CORE_AD_BLOCK_OFF_SITES_H_
#define BROWSER_CORE_AD_BLOCK_OFF_SITES_H_

#include "base/values.h"

class PrefRegistrySimple;
class PrefService;

namespace browser_core {

inline constexpr char kAdBlockOffSitesPref[] = "browser_core.ad_block.off_sites";

inline constexpr char kAdBlockOffSitesCarriedPref[] = "browser_core.ad_block.off_sites_carried";

void RegisterAdBlockOffSitesPrefs(PrefRegistrySimple* registry);

void CarryOverAdBlockOffSites(PrefService* prefs, const base::ListValue* old_sites);

}

#endif
