#ifndef BROWSER_CORE_LINK_TARGET_H_
#define BROWSER_CORE_LINK_TARGET_H_

#include <cstddef>
#include <string>

class GURL;

namespace browser_core {

struct LinkTarget {
  std::string text;
  size_t domain_begin = 0;
  size_t domain_end = 0;
};

LinkTarget FormatLinkTarget(const GURL& url);

std::string SiteOf(const GURL& url);

}

#endif
