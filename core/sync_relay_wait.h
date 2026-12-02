#ifndef BROWSER_CORE_SYNC_RELAY_WAIT_H_
#define BROWSER_CORE_SYNC_RELAY_WAIT_H_

#include <optional>

#include "base/time/time.h"

namespace browser_core {

inline constexpr base::TimeDelta kLongestRelayWait = base::Minutes(5);
inline constexpr base::TimeDelta kSteadyRelay = base::Seconds(30);

class RelayWait {
 public:
  std::optional<base::TimeDelta> Next();
  void Opened(base::TimeTicks at);
  void Closed(base::TimeTicks at);
  void Reset();

 private:
  base::TimeDelta wait_;
  std::optional<base::TimeTicks> opened_;
};

}

#endif
