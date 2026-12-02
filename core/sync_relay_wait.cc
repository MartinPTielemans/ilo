#include "browser_core/sync_relay_wait.h"

#include <algorithm>

namespace browser_core {

std::optional<base::TimeDelta> RelayWait::Next() {
  if (wait_ == kLongestRelayWait) {
    return std::nullopt;
  }
  wait_ = std::min(wait_.is_zero() ? base::Seconds(2) : wait_ * 2, kLongestRelayWait);
  return wait_;
}

void RelayWait::Opened(base::TimeTicks at) {
  opened_ = at;
}

void RelayWait::Closed(base::TimeTicks at) {
  if (opened_ && at - *opened_ >= kSteadyRelay) {
    wait_ = base::TimeDelta();
  }
  opened_.reset();
}

void RelayWait::Reset() {
  *this = RelayWait();
}

}
