#ifndef BROWSER_CORE_HISTORY_IMPORT_H_
#define BROWSER_CORE_HISTORY_IMPORT_H_

#include <stddef.h>

#include "browser_core/public/browser_core.h"

class Profile;

namespace browser_core {

bool AddImportedHistory(Profile* profile, bc_id id, const bc_history_page* pages, size_t count);

}

#endif
