#ifndef BROWSER_CORE_SYSTEM_ENGINE_CHOICES_H_
#define BROWSER_CORE_SYSTEM_ENGINE_CHOICES_H_

#include <string>
#include <string_view>
#include <vector>

#include "base/memory/raw_ref.h"

class GURL;
class PrefRegistrySimple;
class PrefService;

namespace browser_core::system_engine {

inline constexpr char kSitesPref[] = "browser_core.system_engine.sites";
inline constexpr char kClosedNotesPref[] = "browser_core.system_engine.closed_notes";
inline constexpr char kListedOffPref[] = "browser_core.system_engine.listed_off";

void RegisterChoicePrefs(PrefRegistrySimple* registry);

std::vector<std::string_view> ListedServices();

std::string SiteOf(const GURL& url);

class Choices {
 public:
  explicit Choices(PrefService& prefs, std::string_view test_host = {});

  std::string_view ListedEntry(const GURL& url) const;

  bool Remembered(const GURL& url) const;
  void Remember(const GURL& url);
  void Forget(const GURL& url);
  bool NoteClosed(const GURL& url) const;
  void CloseNote(const GURL& url);
  bool KeptInChromium(const GURL& url) const;
  std::vector<std::string> Sites() const;
  std::vector<std::string> KeptSites() const;
  bool Offered(std::string_view site) const;
  void ForgetChoices(const GURL& url);
  void Clear();

 private:
  bool Holds(const char* pref, std::string_view value) const;
  std::vector<std::string> Strings(const char* pref) const;

  const raw_ref<PrefService> prefs_;
  const std::string_view test_host_;
};

}

#endif
