#include "browser_core/cdp_values.h"

#include <algorithm>
#include <utility>

#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_split.h"
#include "base/strings/string_util.h"

namespace browser_core {

namespace {

template <typename Same>
std::optional<std::string> FindAttribute(const base::DictValue& node,
                                         std::string_view name,
                                         Same same) {
  const base::ListValue* attributes = node.FindList("attributes");
  for (size_t i = 0; attributes && i + 1 < attributes->size(); i += 2) {
    const std::string* each = (*attributes)[i].GetIfString();
    const std::string* value = (*attributes)[i + 1].GetIfString();
    if (each && value && same(*each, name)) {
      return *value;
    }
  }
  return std::nullopt;
}

bool Says(const base::DictValue& node, std::string_view name, std::string_view value) {
  const std::optional<std::string> said = CdpAttributeAnyCase(node, name);
  return said && base::EqualsCaseInsensitiveASCII(*said, value);
}

bool Holds(const base::DictValue& node, std::string_view name) {
  return CdpAttributeAnyCase(node, name).has_value();
}

bool IsNamed(const base::DictValue& node, std::string_view name) {
  const std::string* each = node.FindString("nodeName");
  return each && base::EqualsCaseInsensitiveASCII(*each, name);
}

bool ShutsTyping(const base::DictValue& node) {
  const std::string role = CdpAttributeAnyCase(node, "role").value_or("");
  const std::vector<std::string_view> roles = base::SplitStringPiece(
      role, base::kWhitespaceASCII, base::TRIM_WHITESPACE, base::SPLIT_WANT_NONEMPTY);
  const std::string_view first = roles.empty() ? std::string_view() : roles.front();
  return Holds(node, "hidden") || Holds(node, "inert") || Says(node, "aria-hidden", "true") ||
         (IsNamed(node, "fieldset") && Holds(node, "disabled")) ||
         base::EqualsCaseInsensitiveASCII(first, "listbox") ||
         base::EqualsCaseInsensitiveASCII(first, "combobox");
}

void FindTypingFields(const base::DictValue& node, std::vector<const base::DictValue*>& found) {
  if (const base::ListValue* roots = node.FindList("shadowRoots")) {
    for (const base::Value& root : *roots) {
      const base::DictValue* dict = root.GetIfDict();
      const std::string* kind = dict ? dict->FindString("shadowRootType") : nullptr;
      if (dict && (!kind || *kind != "user-agent")) {
        FindTypingFields(*dict, found);
      }
    }
  }
  if (const base::ListValue* children = node.FindList("children")) {
    for (const base::Value& child : *children) {
      const base::DictValue* dict = child.GetIfDict();
      if (!dict || dict->FindInt("nodeType") != 1 || ShutsTyping(*dict)) {
        continue;
      }
      if (!CdpTakesText(*dict)) {
        FindTypingFields(*dict, found);
      } else if (!Holds(*dict, "disabled") && !Holds(*dict, "readonly")) {
        found.push_back(dict);
      }
    }
  }
}

std::string ErrorJson(std::string_view message) {
  return base::WriteJson(base::DictValue().Set("message", message)).value_or("{}");
}

}

std::optional<std::string> CdpCommand(int id,
                                      std::string_view method,
                                      base::DictValue params,
                                      std::string_view session) {
  base::DictValue command =
      base::DictValue().Set("id", id).Set("method", method).Set("params", std::move(params));
  if (!session.empty()) {
    command.Set("sessionId", session);
  }
  return base::WriteJson(command);
}

std::optional<base::DictValue> CdpParse(base::span<const uint8_t> message) {
  return base::JSONReader::ReadDict(
      std::string_view(reinterpret_cast<const char*>(message.data()), message.size()),
      base::JSON_PARSE_RFC);
}

std::optional<std::string> CdpAttribute(const base::DictValue& node, std::string_view name) {
  return FindAttribute(node, name, [](std::string_view a, std::string_view b) { return a == b; });
}

std::optional<std::string> CdpAttributeAnyCase(const base::DictValue& node, std::string_view name) {
  return FindAttribute(node, name, [](std::string_view a, std::string_view b) {
    return base::EqualsCaseInsensitiveASCII(a, b);
  });
}

std::optional<gfx::RectF> CdpQuadBounds(const base::ListValue& quad) {
  if (quad.size() < 8) {
    return std::nullopt;
  }
  double xs[4];
  double ys[4];
  for (size_t corner = 0; corner < 4; ++corner) {
    xs[corner] = quad[2 * corner].GetIfDouble().value_or(0);
    ys[corner] = quad[2 * corner + 1].GetIfDouble().value_or(0);
  }
  const auto [left, right] = std::ranges::minmax(xs);
  const auto [top, bottom] = std::ranges::minmax(ys);
  return gfx::RectF(static_cast<float>(left), static_cast<float>(top),
                    static_cast<float>(right - left), static_cast<float>(bottom - top));
}

bool CdpTakesText(const base::DictValue& node) {
  if (node.FindInt("nodeType") != 1) {
    return false;
  }
  if (IsNamed(node, "textarea")) {
    return true;
  }
  if (IsNamed(node, "input")) {
    static constexpr std::string_view kNoText[] = {"hidden", "checkbox", "radio", "button",
                                                   "submit", "reset",    "image", "file",
                                                   "range",  "color"};
    const std::string type = base::ToLowerASCII(CdpAttributeAnyCase(node, "type").value_or(""));
    return !std::ranges::contains(kNoText, std::string_view(type));
  }
  return Says(node, "contenteditable", "") || Says(node, "contenteditable", "true") ||
         Says(node, "contenteditable", "plaintext-only");
}

std::vector<const base::DictValue*> CdpTypingFieldsInside(const base::DictValue& node) {
  std::vector<const base::DictValue*> found;
  FindTypingFields(node, found);
  return found;
}

std::optional<int> CdpReplyId(std::string_view message) {
  static constexpr std::string_view kStart = "{\"id\":";
  if (!message.starts_with(kStart)) {
    return std::nullopt;
  }
  const std::string_view rest = message.substr(kStart.size());
  const size_t digits = rest.find_first_not_of("0123456789");
  if (digits == 0 || digits == std::string_view::npos ||
      (rest[digits] != ',' && rest[digits] != '}')) {
    return std::nullopt;
  }
  int id = 0;
  return base::StringToInt(rest.substr(0, digits), &id) ? std::optional<int>(id) : std::nullopt;
}

CdpOutcome CdpOutcomeOf(const base::DictValue* response) {
  if (!response) {
    return {false, ErrorJson("The tab's page closed or detached before it answered.")};
  }
  if (const base::DictValue* error = response->FindDict("error")) {
    return {false, base::WriteJson(*error).value_or(ErrorJson("The page's error can't be read."))};
  }
  const base::DictValue* result = response->FindDict("result");
  return {true, result ? base::WriteJson(*result).value_or("{}") : "{}"};
}

}
