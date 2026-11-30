#ifndef BROWSER_CORE_PROFILE_READS_H_
#define BROWSER_CORE_PROFILE_READS_H_

#include <cstddef>
#include <cstdint>

#include "browser_core/public/browser_core.h"

class GURL;

namespace browser_core {

void ReadOnProfile(bc_id profile, uint64_t read, const GURL& url, size_t max_bytes,
                   int64_t timeout_ms);

}

#endif
