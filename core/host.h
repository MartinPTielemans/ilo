#ifndef BROWSER_CORE_HOST_H_
#define BROWSER_CORE_HOST_H_

#include "browser_core/public/browser_core.h"

namespace browser_core {

const bc_host& Host();

bc_id NewId();

bc_id LastId();

void StartIdsAfter(bc_id last);

bool FromEarlierLaunch(bc_id id);

}

#endif
