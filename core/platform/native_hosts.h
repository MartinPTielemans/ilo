#ifndef BROWSER_CORE_PLATFORM_NATIVE_HOSTS_H_
#define BROWSER_CORE_PLATFORM_NATIVE_HOSTS_H_

#include <string>

#include "base/files/file_path.h"

namespace browser_core::platform {

inline constexpr char kOtherBrowsersDir[] = "other-browsers-dir";

base::FilePath FindOtherBrowsersNativeHost(const std::string& name);

}

#endif
