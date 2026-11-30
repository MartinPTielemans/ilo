#ifndef BROWSER_CORE_AGENT_SPLASH_RULE_H_
#define BROWSER_CORE_AGENT_SPLASH_RULE_H_

#include <vector>

#include "base/values.h"

namespace browser_core {

bool IsSplash(const std::vector<base::ListValue>& trees);

}

#endif
