#ifndef BROWSER_CORE_AX_TEXT_H_
#define BROWSER_CORE_AX_TEXT_H_

#include <functional>
#include <optional>
#include <set>
#include <string>
#include <string_view>

#include "base/values.h"

namespace ui {
struct AXTreeUpdate;
}

namespace browser_core {

std::string TextOf(const ui::AXTreeUpdate& update,
                   const std::set<std::string, std::less<>>& readable);

struct ElementText {
  std::string text;
  bool withheld = false;
};

ElementText TextUnder(const base::ListValue& nodes, int node);

bool IsField(const base::DictValue& node);

bool Has(const base::DictValue& node, std::string_view property);

std::optional<std::string> ValueOf(const base::DictValue& node);

std::string OneSpaced(std::string_view text);
std::u16string OneSpaced(std::u16string_view text);

}

#endif
