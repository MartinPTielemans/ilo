#ifndef BROWSER_CORE_AGENT_SESSION_H_
#define BROWSER_CORE_AGENT_SESSION_H_

#include <cstddef>
#include <string>
#include <string_view>

#include "browser_core/public/browser_core.h"

namespace browser_core {

std::string RefusedAction(std::string_view action);

void AgentActed(const std::string& agent, bc_id tab);

bool EndAgentSession(const std::string& agent, bc_id tab, int why);

size_t EndAgentSessions(const std::string& agent, int why);

bool EndTabSession(bc_id tab, int why);

void Hold(bc_id tab);

bool HandBack(bc_id tab);

bool IsHeld(bc_id tab);

}

#endif
