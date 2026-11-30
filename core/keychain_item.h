#ifndef BROWSER_CORE_KEYCHAIN_ITEM_H_
#define BROWSER_CORE_KEYCHAIN_ITEM_H_

#include <optional>
#include <string>
#include <string_view>

#include "base/functional/function_ref.h"

namespace browser_core {

struct KeychainItem {
  std::string service;
  std::string account;
};

std::optional<KeychainItem> KeychainItemFor(
    base::FunctionRef<std::string(std::string_view)> plist);

}

#endif
