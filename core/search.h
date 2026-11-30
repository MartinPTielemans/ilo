#ifndef BROWSER_CORE_SEARCH_H_
#define BROWSER_CORE_SEARCH_H_

#include <string>
#include <string_view>

#include "url/gurl.h"

class Profile;

namespace browser_core {

void RegisterSearchPrefs();
void SetUpSearch(Profile* profile);

GURL TypedUrl(Profile* profile, std::string_view text);

GURL TypedWithScheme(std::string_view text);

GURL SearchUrl(Profile* profile, const std::u16string& keyword, std::string_view text);

std::string DefaultEngineChoices(Profile* profile);
std::u16string DefaultEngine(Profile* profile);
bool SetDefaultEngine(Profile* profile, const std::u16string& keyword);

}

#endif
