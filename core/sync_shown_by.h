#ifndef BROWSER_CORE_SYNC_SHOWN_BY_H_
#define BROWSER_CORE_SYNC_SHOWN_BY_H_

#include <string>
#include <vector>

namespace browser_core::sync_spaces {

bool ShownElsewhere(const std::string& shown_by,
                    const std::string& here,
                    const std::vector<std::string>& account);

std::string ShownBy(bool showing_here,
                    const std::string& here,
                    const std::string& known,
                    const std::vector<std::string>& account);

}

#endif
