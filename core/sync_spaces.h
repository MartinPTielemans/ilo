#ifndef BROWSER_CORE_SYNC_SPACES_H_
#define BROWSER_CORE_SYNC_SPACES_H_

#include <memory>

class Profile;

namespace syncer {
class DataTypeController;
}

namespace browser_core::sync_spaces {

std::unique_ptr<syncer::DataTypeController> Controller(Profile* profile);

void Changed();

bool NeedsUpdate();

}

#endif
