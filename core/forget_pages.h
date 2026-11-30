#ifndef BROWSER_CORE_FORGET_PAGES_H_
#define BROWSER_CORE_FORGET_PAGES_H_

#include "browser_core/pages_to_forget.h"
#include "browser_core/public/browser_core.h"

class Profile;

namespace browser_core {

void ForgetPages(const PagesToForget& pages, Profile* profile, bc_id tab);

}

#endif
