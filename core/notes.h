#ifndef BROWSER_CORE_NOTES_H_
#define BROWSER_CORE_NOTES_H_

#include <string>

class Profile;

namespace browser_core::notes {

void RegisterProfilePrefs();

std::string Service(Profile* profile);
void SetService(Profile* profile, const std::string& service);

}

#endif
