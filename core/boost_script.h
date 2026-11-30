#ifndef BROWSER_CORE_BOOST_SCRIPT_H_
#define BROWSER_CORE_BOOST_SCRIPT_H_

#include <cstddef>
#include <string>
#include <string_view>

class PrefService;

namespace user_prefs {
class PrefRegistrySyncable;
}

namespace browser_core::boost_script {

inline constexpr size_t kMaxBytes = 256 * 1024;

enum class State {
  kOn,
  kNew,
  kChanged,
  kTooLarge,
};

void RegisterPrefs(user_prefs::PrefRegistrySyncable* registry);

State Check(const PrefService& prefs, std::string_view site, std::string_view script);

bool TurnOn(PrefService& prefs, std::string_view site, std::string_view script);

void Forget(PrefService& prefs, std::string_view site);

}

#endif
