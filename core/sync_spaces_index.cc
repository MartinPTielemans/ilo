#include "browser_core/sync_spaces_index.h"

#include <vector>

#include "base/strings/string_util.h"
#include "browser_core/space.h"
#include "browser_core/sync_shown.h"
#include "browser_core/sync_today_folders.h"

namespace browser_core::sync_spaces {

using Entity = sync_spaces_pb::SpaceEntity;

std::string Key(const base::Uuid& id) {
  return id.AsLowercaseString();
}

std::string NodeKey(const std::string& key) {
  return base::StartsWith(key, kTodayPrefix) ? key.substr(sizeof(kTodayPrefix) - 1) : key;
}

bool Synced(const Space* space) {
  return !space->agent() && space->node().id.is_valid();
}

std::optional<Entity> Parse(const syncer::EntityData& data) {
  Entity entity;
  if (!data.specifics.has_ilo_space() ||
      !entity.ParseFromString(data.specifics.ilo_space().entity()) ||
      base::StartsWith(entity.id(), kTodayPrefix) !=
          (entity.kind() == Entity::TODAY || entity.kind() == Entity::TODAY_FOLDER) ||
      !base::Uuid::ParseLowercase(NodeKey(entity.id())).is_valid()) {
    return std::nullopt;
  }
  return entity;
}

bool Valid(const syncer::EntityData& data) {
  return Parse(data).has_value() || ParseShown(data).has_value();
}

Locals Index() {
  Locals index;
  for (Space* space : Space::All()) {
    if (!Synced(space)) {
      continue;
    }
    index[Key(space->node().id)] = {space, 0};
    const std::vector<bc_id> today_folders = space->TodayFolders();
    for (const std::vector<bc_id>* rows :
         {&space->pinned_rows(), &space->today(), &today_folders}) {
      for (bc_id row : *rows) {
        if (const Space::Node* node = space->NodeOf(row)) {
          index[Key(node->id)] = {space, row};
        }
      }
    }
  }
  return index;
}

void Place(Locals& index, const Entity& entity, base::FunctionRef<Local()> put) {
  const std::string node = NodeKey(entity.id());
  const bool space = entity.kind() == Entity::SPACE;
  const bool folder = entity.kind() == Entity::FOLDER || entity.kind() == Entity::TODAY_FOLDER;
  auto here = index.find(node);
  const Local was = here != index.end() ? here->second : Local();
  const bool elsewhere = was.space && !space && was.space != index.at(entity.space()).space;
  const bc_id was_in = was.row && !elsewhere ? was.space->FolderOf(was.row) : 0;
  const Local placed = put();
  if (elsewhere || folder || (was_in && !was.space->IsFolder(was_in))) {
    index = Index();
  } else if (placed.space && (placed.row || space)) {
    index[node] = placed;
  }
}

}
