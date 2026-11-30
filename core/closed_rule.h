#ifndef BROWSER_CORE_CLOSED_RULE_H_
#define BROWSER_CORE_CLOSED_RULE_H_

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "base/time/time.h"
#include "base/uuid.h"
#include "base/values.h"
#include "ui/gfx/geometry/rect.h"

namespace browser_core {

struct ClosedWindow {
  uint64_t id = 0;
  base::Time closed;
  gfx::Rect bounds;
  bool maximized = false;
  bool fullscreen = false;
  double sidebar_width = 0;
  base::Uuid space;
  base::Uuid tab;
  std::string profile;
};

}

namespace browser_core::closed_rule {

inline constexpr size_t kWithHistory = 25;

struct Closed {
  uint64_t id = 0;
  bool window = false;
  base::Time at;
  std::string profile;
  bool by_user = false;
};

std::vector<Closed> Merged(const std::vector<Closed>& tabs, const std::vector<Closed>& windows);

std::optional<size_t> Next(const std::vector<Closed>& newest_first, const std::string& profile);

void Save(const Closed& closed, base::DictValue& dict);
void Load(const base::DictValue& dict, Closed& closed);

std::vector<uint64_t> WithHistory(const std::vector<Closed>& newest_first);

base::DictValue SaveWindow(const ClosedWindow& window);
std::optional<ClosedWindow> LoadWindow(const base::DictValue& dict);

}

#endif
