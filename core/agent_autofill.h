#ifndef BROWSER_CORE_AGENT_AUTOFILL_H_
#define BROWSER_CORE_AGENT_AUTOFILL_H_

#include "browser_core/public/browser_core.h"

namespace content {
class WebContents;
}

namespace browser_core {

bool IsAgentTab(content::WebContents* contents);

bool RefuseAgentPasskey(content::WebContents* contents, bool asks);

void FillForUser(bc_id tab);

bool SavedLoginFits(content::WebContents* contents);

}

#endif
