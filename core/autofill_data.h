#ifndef BROWSER_CORE_AUTOFILL_DATA_H_
#define BROWSER_CORE_AUTOFILL_DATA_H_

#include <string>

#include "browser_core/public/browser_core.h"

namespace browser_core {

namespace autofill_data {

void Read(bc_id profile);
void Remove(bc_id profile, const std::string& key);

}

}

#endif
