#ifndef BROWSER_CORE_LINK_PREVIEW_RULE_H_
#define BROWSER_CORE_LINK_PREVIEW_RULE_H_

#include <string>
#include <string_view>

namespace browser_core {

class LinkPreviewAsk {
 public:
  void Keep(std::string_view url);
  bool Take(std::string_view url);
  void Forget();

 private:
  std::string asked_;
};

}

#endif
