#ifndef BROWSER_CORE_SYNC_SPACES_H_
#define BROWSER_CORE_SYNC_SPACES_H_

#include <memory>

#include "browser_core/public/browser_core.h"

class Profile;

namespace browser_core {
class Space;
}

namespace syncer {
class DataTypeController;
}

namespace browser_core::sync_spaces {

std::unique_ptr<syncer::DataTypeController> Controller(Profile* profile);

void Changed();

bool ShownElsewhere(const Space& space, bc_id row);

bool NeedsUpdate();

}

#endif
