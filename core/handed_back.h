#ifndef BROWSER_CORE_HANDED_BACK_H_
#define BROWSER_CORE_HANDED_BACK_H_

#include <cstddef>
#include <map>
#include <optional>
#include <vector>

#include "base/functional/function_ref.h"
#include "browser_core/public/browser_core.h"
#include "browser_core/space.h"
#include "components/sync/base/unique_position.h"
#include "url/gurl.h"

namespace browser_core::handed_back {

struct Pin {
  struct Folder {
    bc_id id = 0;
    Space::Node node;
  };
  GURL url;
  std::vector<Folder> folders;
};

std::optional<Pin> PinOf(const Space& space, bc_id tab);

size_t Among(const Space& home,
             const std::vector<bc_id>& rows,
             const Space::Node& node,
             base::FunctionRef<const syncer::UniquePosition*(bc_id)> place_of);

struct Held {
  bc_id tab = 0;
  Space::Node node;
  Pin pin;
};

struct Pinned {
  std::vector<bc_id> rows;
  std::map<bc_id, bc_id> folders;
};

Pinned PinnedWith(const Space& home, const std::vector<Held>& held);

bc_id TodayFolderOf(const Space& space, bc_id tab);

struct HeldToday {
  bc_id tab = 0;
  Space::Node node;
  bc_id folder = 0;
};

struct Today {
  std::vector<bc_id> rows;
  std::map<bc_id, bc_id> folders;
};

Today TodayWith(const Space& home, const std::vector<HeldToday>& held);

struct Place {
  size_t index = 0;
  bc_id folder = 0;
};

std::optional<Place> PlaceOf(const std::vector<bc_id>& rows,
                             const std::map<bc_id, bc_id>& folders,
                             bc_id tab);

void Put(Space& home,
         bc_id tab,
         const Space::Node& node,
         const std::vector<bc_id>& split,
         const std::optional<Pin>& pin,
         bc_id today_folder);

}

#endif
