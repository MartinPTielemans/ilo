#ifndef BROWSER_CORE_ARRANGE_RULE_H_
#define BROWSER_CORE_ARRANGE_RULE_H_

#include <string_view>

#include "base/functional/function_ref.h"

namespace browser_core::arrange_rule {

bool MayStart(std::string_view site, bool off_the_record, bool in_agent_space);

bool GiveToAgent(base::FunctionRef<void()> end_arrange, base::FunctionRef<bool()> move);

}

#endif
