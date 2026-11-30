#ifndef BROWSER_CORE_SIDEBAR_BACKUPS_H_
#define BROWSER_CORE_SIDEBAR_BACKUPS_H_

#include <vector>

#include "base/time/time.h"

namespace browser_core {

inline constexpr base::TimeDelta kBackupGap = base::Hours(1);

std::vector<base::Time> BackupsKept(const std::vector<base::Time>& times, base::Time now);

}

#endif
