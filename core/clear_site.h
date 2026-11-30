#ifndef BROWSER_CORE_CLEAR_SITE_H_
#define BROWSER_CORE_CLEAR_SITE_H_

#include "browser_core/platform/system_page.h"
#include "browser_core/public/browser_core.h"

namespace browser_core {

void ClearSiteAndReload(bc_id tab, platform::SiteData what);

}

#endif
