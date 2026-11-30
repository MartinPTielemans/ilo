#ifndef BROWSER_CORE_SYNC_TODAY_FOLDERS_H_
#define BROWSER_CORE_SYNC_TODAY_FOLDERS_H_

#include <map>
#include <string>

#include "browser_core/sync_spaces.pb.h"

namespace browser_core::sync_spaces {

inline constexpr char kTodayPrefix[] = "today:";

std::string TodayFolderOf(const sync_spaces_pb::SpaceEntity& tab,
                          const std::map<std::string, sync_spaces_pb::SpaceEntity>& known);

void SetTodayFolder(sync_spaces_pb::SpaceEntity& tab, const std::string& folder);

}

#endif
