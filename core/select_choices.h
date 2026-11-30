#ifndef BROWSER_CORE_SELECT_CHOICES_H_
#define BROWSER_CORE_SELECT_CHOICES_H_

#include <map>
#include <string>
#include <vector>

#include "base/values.h"

namespace browser_core {

std::map<std::string, std::vector<std::string>> SelectChoices(const base::ListValue& nodes);

}

#endif
