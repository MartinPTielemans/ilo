#ifndef BROWSER_CORE_CLOSED_WINDOWS_H_
#define BROWSER_CORE_CLOSED_WINDOWS_H_

#include <optional>
#include <string>
#include <vector>

#include "browser_core/closed_rule.h"
#include "browser_core/public/browser_core.h"

namespace browser_core {

const std::vector<ClosedWindow>& ClosedWindows();
void LoadClosedWindows(std::vector<ClosedWindow> windows);
void KeepClosedWindow(ClosedWindow window);
std::optional<ClosedWindow> TakeClosedWindow(bc_id id);

}

#endif
