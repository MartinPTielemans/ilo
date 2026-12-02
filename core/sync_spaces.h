#ifndef BROWSER_CORE_SYNC_SPACES_H_
#define BROWSER_CORE_SYNC_SPACES_H_

#include <map>
#include <memory>

#include "base/functional/callback_forward.h"
#include "base/time/time.h"
#include "browser_core/public/browser_core.h"

class Profile;

namespace syncer {
class DataTypeController;
}

namespace browser_core::sync_spaces {

std::unique_ptr<syncer::DataTypeController> Controller(Profile* profile);

void Changed();

void Away();

void Off();

void SyncActive(bool active);

void Downloaded(base::Time started, bool spaces, bool devices);

bool Heard();

std::map<bc_id, base::Time> ShownElsewhere();

void ShownChanged();

void StopShowing(base::OnceClosure done);

bool NeedsUpdate();

}

#endif
