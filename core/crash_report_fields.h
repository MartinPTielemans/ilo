#ifndef BROWSER_CORE_CRASH_REPORT_FIELDS_H_
#define BROWSER_CORE_CRASH_REPORT_FIELDS_H_

#include <string>
#include <string_view>

namespace browser_core::crash_reports {

std::string SentryFields(std::string_view release, std::string_view environment);

}

#endif
