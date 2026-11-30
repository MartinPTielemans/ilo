#ifndef BROWSER_CORE_IDLE_UNLOAD_H_
#define BROWSER_CORE_IDLE_UNLOAD_H_

#include "base/time/time.h"

namespace browser_core {

void UnloadIdleTabsSoon();

void AgeTabsForTesting(base::TimeDelta by);

}

#endif
