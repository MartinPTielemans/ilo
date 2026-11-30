#ifndef BROWSER_CORE_PLATFORM_APP_LIBRARY_H_
#define BROWSER_CORE_PLATFORM_APP_LIBRARY_H_

#include <string>
#include <vector>

#include "browser_core/public/browser_core.h"

namespace browser_core::platform {

const bc_host* LoadApp(const std::vector<std::string>& given, std::vector<std::string>* switches);

}

#endif
