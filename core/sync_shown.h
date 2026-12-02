#ifndef BROWSER_CORE_SYNC_SHOWN_H_
#define BROWSER_CORE_SYNC_SHOWN_H_

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/function_ref.h"
#include "base/time/time.h"
#include "browser_core/sync_spaces.pb.h"

namespace browser_core::sync_spaces {

inline constexpr char kShownPrefix[] = "shown:";
inline constexpr base::TimeDelta kShownRenewal = base::Days(1);

using ShownLists = std::map<std::string, sync_spaces_pb::SpaceEntity>;

bool IsShownKey(const std::string& key);
std::string ShownKey(const std::string& device);
std::string DeviceOf(const std::string& key);

sync_spaces_pb::SpaceEntity ShownList(const std::string& device,
                                      std::vector<std::string> tabs,
                                      base::Time now);
sync_spaces_pb::SpaceEntity Received(sync_spaces_pb::SpaceEntity list, base::Time now);

struct ShownWrite {
  std::vector<std::string> deleted;
  std::optional<sync_spaces_pb::SpaceEntity> put;

  bool empty() const { return deleted.empty() && !put; }
};

ShownWrite WriteShown(const ShownLists& lists,
                      const std::string& here,
                      base::FunctionRef<bool(const std::string& device)> ours,
                      std::vector<std::string> tabs,
                      base::Time now);

std::map<std::string, base::Time> ShownElsewhere(
    const ShownLists& lists,
    base::FunctionRef<bool(const std::string& device)> elsewhere);

}

#endif
