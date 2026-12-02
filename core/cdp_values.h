#ifndef BROWSER_CORE_CDP_VALUES_H_
#define BROWSER_CORE_CDP_VALUES_H_

#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/containers/span.h"
#include "base/values.h"
#include "ui/gfx/geometry/rect_f.h"

namespace browser_core {

std::optional<std::string> CdpCommand(int id,
                                      std::string_view method,
                                      base::DictValue params,
                                      std::string_view session);

std::optional<base::DictValue> CdpParse(base::span<const uint8_t> message);

std::optional<std::string> CdpAttribute(const base::DictValue& node, std::string_view name);
std::optional<std::string> CdpAttributeAnyCase(const base::DictValue& node, std::string_view name);

std::optional<gfx::RectF> CdpQuadBounds(const base::ListValue& quad);

bool CdpTakesText(const base::DictValue& node);
std::vector<const base::DictValue*> CdpTypingFieldsInside(const base::DictValue& node);

std::optional<int> CdpReplyId(std::string_view message);

struct CdpOutcome {
  bool ok = false;
  std::string json;
};

CdpOutcome CdpOutcomeOf(const base::DictValue* response);

}

#endif
