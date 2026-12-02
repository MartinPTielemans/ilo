#ifndef BROWSER_CORE_SYNC_SPACES_INDEX_H_
#define BROWSER_CORE_SYNC_SPACES_INDEX_H_

#include <map>
#include <optional>
#include <string>

#include "base/functional/function_ref.h"
#include "base/uuid.h"
#include "browser_core/public/browser_core.h"
#include "browser_core/sync_spaces.pb.h"
#include "components/sync/protocol/entity_data.h"

namespace browser_core {
class Space;
}

namespace browser_core::sync_spaces {

struct Local {
  Space* space = nullptr;
  bc_id row = 0;

  bool operator==(const Local&) const = default;
};

using Locals = std::map<std::string, Local>;

std::string Key(const base::Uuid& id);

std::string NodeKey(const std::string& key);

bool Synced(const Space* space);

std::optional<sync_spaces_pb::SpaceEntity> Parse(const syncer::EntityData& data);

bool Valid(const syncer::EntityData& data);

Locals Index();

void Place(Locals& index,
           const sync_spaces_pb::SpaceEntity& entity,
           base::FunctionRef<Local()> put);

}

#endif
