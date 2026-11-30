#ifndef BROWSER_CORE_AGENT_TABS_CLOSE_RULE_H_
#define BROWSER_CORE_AGENT_TABS_CLOSE_RULE_H_

#include <optional>

#include "base/time/time.h"

namespace browser_core::agent_tabs_close_rule {

inline constexpr double kChoices[] = {0, 300, 600, 900, 1800, 3600, 7200};
inline constexpr double kDefault = 900;

double Choice(double seconds);
std::optional<base::TimeDelta> After(double choice);

class Clock {
 public:
  void Acted(base::Time now);
  void SetWorking(bool working, base::Time now);
  bool working() const { return working_; }
  std::optional<base::Time> DueAt(std::optional<base::TimeDelta> after) const;
  bool Due(base::Time now, std::optional<base::TimeDelta> after) const;

 private:
  std::optional<base::Time> last_;
  bool working_ = false;
};

struct Tab {
  bool handed = false;
  bool held = false;
  bool pinned = false;
  bool shown = false;
};

bool Own(const Tab& tab);
bool ClosesNow(const Tab& tab);

}

#endif
