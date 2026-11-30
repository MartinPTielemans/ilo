#ifndef BROWSER_CORE_TAB_RECENT_RULE_H_
#define BROWSER_CORE_TAB_RECENT_RULE_H_

#include <optional>
#include <string>
#include <string_view>

#include "browser_core/live_folder_rule.h"
#include "url/gurl.h"

namespace browser_core::tab_recent {

inline constexpr int kPullRequests = 1;

struct Asker {
  bool kept = false;
  bool users = false;
  GURL committed;
  std::string profile;
};

int SourceOf(const Asker& tab);

std::optional<live_folder::Outcome> OutcomeFor(int source,
                                               std::string_view asked,
                                               const std::optional<Asker>& now,
                                               const live_folder::Kept& kept);

}

#endif
