#ifndef BROWSER_CORE_QUIT_STORES_WAIT_H_
#define BROWSER_CORE_QUIT_STORES_WAIT_H_

#include <optional>
#include <string>

#include "base/functional/callback.h"
#include "base/time/time.h"

namespace browser_core {

enum class StoresWritten {
  kNone,
  kWritten,
  kNoWay,
};

inline constexpr base::TimeDelta kStoresWriteLimit = base::Seconds(1);

void WaitForStores(base::OnceCallback<void(base::OnceCallback<void(StoresWritten)>)> write,
                   base::OnceCallback<void(std::optional<std::string> line)> done);

}

#endif
