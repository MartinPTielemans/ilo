#ifndef BROWSER_CORE_SITE_SEARCHES_H_
#define BROWSER_CORE_SITE_SEARCHES_H_

#include <string>

class PrefService;
class TemplateURL;
class TemplateURLService;

namespace user_prefs {
class PrefRegistrySyncable;
}

namespace browser_core {

void RegisterSiteSearchesPrefs(user_prefs::PrefRegistrySyncable* registry);

void SeedSiteSearches(PrefService* prefs, TemplateURLService* engines);

const TemplateURL* SiteStarted(TemplateURLService* engines, const std::u16string& text);

}

#endif
