#ifndef BROWSER_CORE_OTHER_TABS_H_
#define BROWSER_CORE_OTHER_TABS_H_

#include <string>
#include <vector>

#include "base/time/time.h"

namespace sessions {
struct SessionTab;
}

namespace browser_core {

struct OtherComputer {
  std::string name;
  std::string os;
  base::Time seen;
  std::vector<const sessions::SessionTab*> tabs;
};

struct OtherTab {
  std::string url;
  std::string title;
  std::string computer;
  std::string os;
  base::Time seen;
  bool operator==(const OtherTab&) const = default;
};

std::vector<OtherTab> OtherTabsOf(const std::vector<OtherComputer>& computers);

}

#endif
