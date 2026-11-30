#ifndef BROWSER_CORE_HELD_PAGE_RULE_H_
#define BROWSER_CORE_HELD_PAGE_RULE_H_

#include <string_view>
#include <vector>

namespace ui {
struct AXTreeUpdate;
}

namespace browser_core::held_page_rule {

struct Facts {
  bool password = false;
  bool one_time_code = false;
  bool captcha = false;

  friend bool operator==(const Facts&, const Facts&) = default;
};

struct Field {
  bool password = false;
  bool focusable = false;
  bool one_time_code = false;
};

Facts FactsOf(const std::vector<Field>& fields);

bool HoldsWord(std::string_view name, std::string_view words);

bool CaptchaIn(const ui::AXTreeUpdate& update, std::string_view words);

bool Add(Facts& known, const Facts& more);

}

#endif
