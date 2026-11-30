#ifndef BROWSER_CORE_PAGES_TO_FORGET_H_
#define BROWSER_CORE_PAGES_TO_FORGET_H_

#include <set>

#include "url/gurl.h"
#include "url/origin.h"

namespace browser_core {

class PagesToForget {
 public:
  void Asked(const GURL& url);

  void Kept(int unique_id);

  const std::set<GURL>& pages() const { return pages_; }
  const std::set<url::Origin>& origins() const { return origins_; }
  const std::set<int>& navigations() const { return navigations_; }

 private:
  std::set<GURL> pages_;
  std::set<url::Origin> origins_;
  std::set<int> navigations_;
};

}

#endif
