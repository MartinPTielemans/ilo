#ifndef BROWSER_CORE_SYNC_SETTINGS_H_
#define BROWSER_CORE_SYNC_SETTINGS_H_

#include <memory>

class Profile;

namespace syncer {
class DataTypeController;
}

namespace browser_core::sync_settings {

std::unique_ptr<syncer::DataTypeController> Controller(Profile* profile);

void Read();

void Changed();

}

#endif
