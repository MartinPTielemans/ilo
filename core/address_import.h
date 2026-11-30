#ifndef BROWSER_CORE_ADDRESS_IMPORT_H_
#define BROWSER_CORE_ADDRESS_IMPORT_H_

#include <stddef.h>

#include "browser_core/public/browser_core.h"

class Profile;

namespace browser_core {

bool AddImportedAddresses(Profile* profile, bc_id id, const bc_address* addresses, size_t count);

}

#endif
