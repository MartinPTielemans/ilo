#include "browser_core/archive_rule.h"

#include <algorithm>

namespace browser_core::archive_rule {

std::optional<base::TimeDelta> FromPref(double seconds, base::TimeDelta fallback) {
  if (seconds == kNever) {
    return std::nullopt;
  }
  return seconds > 0 ? base::Seconds(seconds) : fallback;
}

std::optional<base::Time> DueAt(base::Time last_seen, std::optional<base::TimeDelta> after) {
  if (!after) {
    return std::nullopt;
  }
  return last_seen + *after;
}

std::optional<base::TimeDelta> InSpace(bool agent, std::optional<base::TimeDelta> after) {
  if (agent) {
    return std::nullopt;
  }
  return after;
}

std::optional<base::TimeDelta> ShownElsewhere(bool shown, std::optional<base::TimeDelta> after) {
  if (!shown || !after) {
    return after;
  }
  return std::max(*after, kShownElsewhereFor);
}

}
