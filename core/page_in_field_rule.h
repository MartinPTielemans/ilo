#ifndef BROWSER_CORE_PAGE_IN_FIELD_RULE_H_
#define BROWSER_CORE_PAGE_IN_FIELD_RULE_H_

#include <optional>

namespace browser_core {

class PageInField {
 public:
  struct Now {
    bool agents = false;
    bool editable = false;
    bool focused = false;
    bool key = false;
  };

  std::optional<bool> Update(const Now& now);
  std::optional<bool> Closed();

 private:
  bool said_ = false;
};

void PageInFieldsSpacesChanged();

}

#endif
