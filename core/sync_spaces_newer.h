#ifndef BROWSER_CORE_SYNC_SPACES_NEWER_H_
#define BROWSER_CORE_SYNC_SPACES_NEWER_H_

#include "browser_core/sync_spaces.pb.h"

namespace browser_core::sync_spaces {

bool WrittenByNewer(const sync_spaces_pb::SpaceEntity& entity);

}

#endif
