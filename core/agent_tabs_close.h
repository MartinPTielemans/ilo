#ifndef BROWSER_CORE_AGENT_TABS_CLOSE_H_
#define BROWSER_CORE_AGENT_TABS_CLOSE_H_

#include <string>

#include "browser_core/public/browser_core.h"

namespace browser_core {

void ThreadWorking(const std::string& agent, bool working);
void ThreadActed(const std::string& agent);
void ThreadTabsRearm();
void ThreadTabHidden(bc_id tab);

}

#endif
