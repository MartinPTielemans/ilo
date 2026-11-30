#ifndef BROWSER_CORE_DAILY_COUNT_H_
#define BROWSER_CORE_DAILY_COUNT_H_

#include <string_view>

#include "base/functional/callback.h"

namespace browser_core::daily_count {

void Send(std::string_view version,
          std::string_view channel,
          bool first,
          bool weekly,
          bool monthly,
          base::OnceCallback<void(bool)> sent);

}

#endif
