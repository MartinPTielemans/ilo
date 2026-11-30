#ifndef BROWSER_CORE_HISTORY_LIST_H_
#define BROWSER_CORE_HISTORY_LIST_H_

#include <stddef.h>
#include <stdint.h>

#include <utility>
#include <vector>

#include "browser_core/public/browser_core.h"

class GURL;
class Profile;

namespace browser_core {

bool ListHistory(Profile* profile,
                 bc_id id,
                 uint64_t request,
                 int64_t before,
                 const char* text,
                 size_t max);

void PickProfileForSite(const std::vector<std::pair<bc_id, Profile*>>& profiles,
                        const GURL& url,
                        uint64_t request);

}

#endif
