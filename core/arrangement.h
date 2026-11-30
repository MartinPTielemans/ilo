#ifndef BROWSER_CORE_ARRANGEMENT_H_
#define BROWSER_CORE_ARRANGEMENT_H_

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>

#include "base/values.h"

class PrefService;

namespace user_prefs {
class PrefRegistrySyncable;
}

namespace browser_core::arrangement {

inline constexpr size_t kMaxBytes = 64 * 1024;
inline constexpr size_t kMaxChanges = 64;
inline constexpr size_t kMaxString = 2 * 1024;

enum class State {
  kOn,
  kNew,
  kChanged,
  kRefused,
};

std::optional<base::DictValue> Parse(std::string_view bytes);

std::string Write(const base::DictValue& arrangement);

void RegisterPrefs(user_prefs::PrefRegistrySyncable* registry);

State Check(const PrefService& prefs, std::string_view site, std::string_view bytes);

bool TurnOn(PrefService& prefs, std::string_view site, std::string_view bytes);

void Forget(PrefService& prefs, std::string_view site);

double Within(double value, double low, double high, double fallback);

struct Lift {
  uint32_t rim = 0;
  uint32_t outline = 0;
  uint32_t shadow = 0;
  double outline_blur = 0;
  double shadow_y = 0;
  double shadow_blur = 0;
};

std::string Shadow(const Lift& lift);

}

#endif
