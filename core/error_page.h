#ifndef BROWSER_CORE_ERROR_PAGE_H_
#define BROWSER_CORE_ERROR_PAGE_H_

#include <string>

#include "base/values.h"

namespace browser_core {

std::string ErrorPageHtml(const base::DictValue& strings);

}

#endif
