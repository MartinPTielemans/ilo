#ifndef BROWSER_CORE_TYPING_KEYS_H_
#define BROWSER_CORE_TYPING_KEYS_H_

#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/values.h"

namespace browser_core {

std::vector<base::DictValue> TypingKeys(const std::u16string& text);

std::vector<base::DictValue> FieldKeys(std::string_view text, bool one_line);

std::optional<std::vector<std::vector<base::DictValue>>> DateFieldKeys(
    std::string_view type,
    std::string_view text,
    const std::vector<std::string>& segments);

}

#endif
