#ifndef BROWSER_CORE_SECURE_CONNECTIONS_H_
#define BROWSER_CORE_SECURE_CONNECTIONS_H_

#include "browser_core/public/browser_core.h"

class Profile;

namespace content {
class NavigationHandle;
}

namespace browser_core {

bool SecureConnections(Profile* profile, bool* on);
bool SetSecureConnections(Profile* profile, bool on);

bool TakesHttpWarning(content::NavigationHandle* navigation);

bool HasHttpWarning(bc_id tab);

void LeaveNoHttpWarning(bc_id tab);

}

#endif
