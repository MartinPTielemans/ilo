#include "browser_core/sync_shown_by.h"

#include <algorithm>

namespace browser_core::sync_spaces {

bool ShownElsewhere(const std::string& shown_by,
                    const std::string& here,
                    const std::vector<std::string>& account) {
  return !shown_by.empty() && shown_by != here &&
         (account.empty() || std::ranges::contains(account, shown_by));
}

std::string ShownBy(bool showing_here,
                    const std::string& here,
                    const std::string& known,
                    const std::vector<std::string>& account) {
  if (ShownElsewhere(known, here, account)) {
    return known;
  }
  return showing_here ? here : std::string();
}

}
