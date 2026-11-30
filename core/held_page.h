#ifndef BROWSER_CORE_HELD_PAGE_H_
#define BROWSER_CORE_HELD_PAGE_H_

#include <vector>

#include "browser_core/public/browser_core.h"

namespace autofill {
class FormData;
}

namespace content {
class RenderFrameHost;
}

namespace browser_core::held_page {

void Watch(bc_id tab);

void Unwatch(bc_id tab);

void FormsRendered(content::RenderFrameHost* frame, const std::vector<autofill::FormData>& forms);

}

#endif
