#ifndef BROWSER_CORE_FOCUS_LEAVING_RULE_H_
#define BROWSER_CORE_FOCUS_LEAVING_RULE_H_

#include "base/functional/function_ref.h"

namespace browser_core::focus_leaving_rule {

enum class Kept {
  kByApp,
  kByPage,
  kAgentsPage,
  kUnshown,
};

Kept Leave(bool agent_tab, bool shown, base::FunctionRef<bool()> ask_app);

const char* Name(Kept kept);

bool Enter(bool agent_tab, base::FunctionRef<void()> give);

}

#endif
