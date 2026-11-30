#ifndef BROWSER_CORE_DEVELOPER_MODE_H_
#define BROWSER_CORE_DEVELOPER_MODE_H_

#include <string>
#include <vector>

#include "url/gurl.h"

class Profile;

namespace browser_core::developer_mode {

void RegisterProfilePrefs();

bool On(Profile* profile, const GURL& url);

bool Switchable(Profile* profile, const GURL& url);

void Set(Profile* profile, const GURL& url, bool on);

std::vector<std::string> Sites(Profile* profile);
void TurnOff(Profile* profile, const std::string& site);

}

#endif
