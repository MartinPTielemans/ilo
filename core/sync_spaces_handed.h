#ifndef BROWSER_CORE_SYNC_SPACES_HANDED_H_
#define BROWSER_CORE_SYNC_SPACES_HANDED_H_

#include <map>
#include <string>

#include "browser_core/sync_spaces.pb.h"

namespace browser_core::sync_spaces {

void SendAsKnown(const std::string& key,
                 const std::map<std::string, sync_spaces_pb::SpaceEntity>& known,
                 std::map<std::string, sync_spaces_pb::SpaceEntity>& sent);

}

#endif
