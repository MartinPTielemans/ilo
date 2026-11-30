#ifndef BROWSER_CORE_TAB_FOLLOW_RULE_H_
#define BROWSER_CORE_TAB_FOLLOW_RULE_H_

#include "ui/base/page_transition_types.h"
#include "url/gurl.h"

namespace browser_core::tab_follow {

inline constexpr ui::PageTransition kTransition = ui::PAGE_TRANSITION_LINK;

bool MayLoad(const GURL& url);

}

#endif
