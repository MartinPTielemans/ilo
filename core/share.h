#ifndef BROWSER_CORE_SHARE_H_
#define BROWSER_CORE_SHARE_H_

#include <cstddef>
#include <cstdint>
#include <string>

#include "browser_core/public/browser_core.h"

namespace content {
class NavigationThrottleRegistry;
}

namespace browser_core {

bool ShareCount(int kind,
                const bc_id* items,
                size_t count,
                size_t* tabs,
                size_t* folders,
                size_t* left_out);
uint64_t ShareMake(int kind, const bc_id* items, size_t count);
void ShareList();
void Unshare(const std::string& id);
bc_id TabAnswerShare(bc_id tab, bc_id space, bool add);

void AddShareThrottle(content::NavigationThrottleRegistry& registry);

}

#endif
