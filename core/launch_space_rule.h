#ifndef BROWSER_CORE_LAUNCH_SPACE_RULE_H_
#define BROWSER_CORE_LAUNCH_SPACE_RULE_H_

#include <cstddef>
#include <optional>
#include <string>
#include <vector>

namespace browser_core {

struct LaunchSpace {
  bool agents = false;
  std::string profile;
};

std::optional<size_t> SpaceShownAtLaunch(const std::vector<LaunchSpace>& spaces,
                                         std::optional<size_t> saved);

}

#endif
