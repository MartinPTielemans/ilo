#ifndef BROWSER_CORE_POPULAR_SITES_H_
#define BROWSER_CORE_POPULAR_SITES_H_

#include <string_view>
#include <vector>

namespace browser_core {

struct PopularSite {
  std::string_view name;
  std::string_view url;
  std::string_view also;
};

std::vector<PopularSite> PopularSitesFor(std::u16string_view text);

}

#endif
