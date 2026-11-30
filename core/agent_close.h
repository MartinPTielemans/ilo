#ifndef BROWSER_CORE_AGENT_CLOSE_H_
#define BROWSER_CORE_AGENT_CLOSE_H_

#include <string>

#include "browser_core/public/browser_core.h"

namespace browser_core {

int AgentCloseTab(bc_id tab, bool discard);

int AgentArchiveTab(const std::string& agent, bc_id tab, bool discard);

}

#endif
