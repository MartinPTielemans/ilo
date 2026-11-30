#ifndef BROWSER_CORE_SEARCH_DEFAULT_H_
#define BROWSER_CORE_SEARCH_DEFAULT_H_

class PrefService;
class TemplateURL;
class TemplateURLService;
struct TemplateURLData;

namespace user_prefs {
class PrefRegistrySyncable;
}

namespace browser_core {

void RegisterSearchDefaultPrefs(user_prefs::PrefRegistrySyncable* registry);

void ForgetPickedDefault(PrefService* prefs);

TemplateURLData GoogleChoice();

bool IsGoogleChoice(const TemplateURL& engine);

void AddGoogleChoice(PrefService* prefs, TemplateURLService* engines);

}

#endif
