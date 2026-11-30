#ifndef BROWSER_CORE_SPACE_DEFAULT_H_
#define BROWSER_CORE_SPACE_DEFAULT_H_

#include <cstddef>

namespace browser_core {

struct FirstSpace {
  bool named = false;
  bool coloured = false;
  size_t today_tabs = 0;
  size_t pinned_rows = 0;
  size_t favorites = 0;
};

bool GivesWay(const FirstSpace& space);

}

#endif
