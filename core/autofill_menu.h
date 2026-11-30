#ifndef BROWSER_CORE_AUTOFILL_MENU_H_
#define BROWSER_CORE_AUTOFILL_MENU_H_

#include "browser_core/public/browser_core.h"

namespace content {
class WebContents;
}

namespace browser_core {

class AutofillMenu {
 public:
  static void Watch(content::WebContents* contents);
  static bool Show(bc_id tab, bool logins);
};

}

#endif
