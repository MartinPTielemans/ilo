#include "browser_core/handed_back.h"

#include <algorithm>
#include <iterator>
#include <map>
#include <utility>

#include "base/functional/function_ref.h"
#include "browser_core/handed_place.h"
#include "components/sync/base/unique_position.h"

namespace browser_core::handed_back {

namespace {

bc_id FolderFor(const Space& home,
                const Pin& pin,
                const Space::Node& node,
                const Space::Node*& by) {
  std::vector<bool> still_there;
  for (const Pin::Folder& folder : pin.folders) {
    still_there.push_back(home.IsFolder(folder.id));
  }
  const size_t in = handed_place::InFolder(still_there);
  by = in == 0 ? &node : &pin.folders[in - 1].node;
  return in < pin.folders.size() ? pin.folders[in].id : 0;
}

using Groups = std::vector<std::vector<bc_id>>;

std::vector<bc_id> PanesOf(const Space& home, const Groups& joined, bc_id row) {
  auto group = std::ranges::find_if(
      joined, [row](const std::vector<bc_id>& panes) { return std::ranges::contains(panes, row); });
  if (group != joined.end()) {
    return *group;
  }
  std::vector<bc_id> panes = home.Panes(row);
  return panes.empty() ? std::vector<bc_id>{row} : panes;
}

size_t Among(const Space& home,
             const Groups& joined,
             const std::vector<bc_id>& rows,
             const Space::Node& node,
             base::FunctionRef<const syncer::UniquePosition*(bc_id)> place_of) {
  std::vector<handed_place::Row> beside;
  beside.reserve(rows.size());
  for (size_t i = 0; i < rows.size(); ++i) {
    const syncer::UniquePosition* place = place_of(rows[i]);
    beside.push_back({
        .before =
            place && place->IsValid() && node.position.IsValid() && place->LessThan(node.position),
        .joined_above = i > 0 && std::ranges::contains(PanesOf(home, joined, rows[i]), rows[i - 1]),
    });
  }
  return handed_place::Among(beside);
}

size_t InSplitOf(const std::vector<bc_id>& group,
                 bc_id tab,
                 const std::vector<bc_id>& split) {
  const auto self = std::ranges::find(split, tab);
  std::vector<bool> was_before;
  for (bc_id pane : group) {
    if (pane != tab) {
      was_before.push_back(std::ranges::find(split, pane) < self);
    }
  }
  return handed_place::InSplit(was_before);
}

void RejoinSplit(Space& home, bc_id tab, const std::vector<bc_id>& split) {
  const bool pinned = home.IsPinned(tab);
  const auto self = std::ranges::find(split, tab);
  const auto with = std::ranges::find_if(split, [&](bc_id pane) {
    return pane != tab &&
           (pinned ? home.IsPinned(pane) : std::ranges::contains(home.today(), pane));
  });
  if (self == split.end() || with == split.end() || !home.Split(tab, *with, GURL())) {
    return;
  }
  home.MoveInSplit(tab, InSplitOf(home.Panes(tab), tab, split));
}

bc_id Rejoined(const Space& home,
               Groups& joined,
               std::vector<bc_id>& rows,
               bc_id tab,
               const std::vector<bc_id>& split) {
  const auto with = std::ranges::find_if(split, [&](bc_id pane) {
    return pane != tab && std::ranges::contains(rows, pane);
  });
  if (!std::ranges::contains(split, tab) || with == split.end()) {
    return 0;
  }
  std::vector<bc_id> group = PanesOf(home, joined, *with);
  if (group.size() >= Space::kMaxPanes || std::ranges::contains(group, tab)) {
    return 0;
  }
  const size_t in = InSplitOf(group, tab, split);
  std::erase(rows, tab);
  rows.insert(std::ranges::find(rows, group.front()) + in, tab);
  group.insert(group.begin() + in, tab);
  std::erase_if(joined, [&](const std::vector<bc_id>& panes) {
    return std::ranges::contains(panes, *with);
  });
  joined.push_back(std::move(group));
  return *with;
}

}

std::optional<Pin> PinOf(const Space& space, bc_id tab) {
  if (!space.IsPinned(tab)) {
    return std::nullopt;
  }
  Pin pin{.url = space.PinnedUrl(tab)};
  for (bc_id folder = space.FolderOf(tab); folder; folder = space.FolderOf(folder)) {
    const Space::Node* node = space.NodeOf(folder);
    pin.folders.push_back({.id = folder, .node = node ? *node : Space::Node()});
  }
  return pin;
}

std::vector<bc_id> SplitWith(std::vector<bc_id> panes,
                             bc_id tab,
                             const std::map<bc_id, std::vector<bc_id>>& handed) {
  const auto in_panes = [&](bc_id pane) { return std::ranges::contains(panes, pane); };
  for (const auto& [given, split] : handed) {
    if (!std::ranges::contains(split, tab) || !in_panes(tab)) {
      continue;
    }
    for (auto pane = split.begin(); pane != split.end(); ++pane) {
      if (!handed.contains(*pane) || in_panes(*pane)) {
        continue;
      }
      const auto above = std::find_if(std::make_reverse_iterator(pane), split.rend(), in_panes);
      panes.insert(above != split.rend()
                       ? std::ranges::find(panes, *above) + 1
                       : std::ranges::find(panes, *std::find_if(pane, split.end(), in_panes)),
                   *pane);
    }
  }
  return panes;
}

Pinned PinnedWith(const Space& home, const std::vector<Held>& held) {
  Pinned with{.rows = home.pinned_rows()};
  std::map<bc_id, const Space::Node*> nodes;
  Groups joined;
  const auto folder_of = [&](bc_id row) {
    auto handed = with.folders.find(row);
    return handed == with.folders.end() ? home.FolderOf(row) : handed->second;
  };
  const auto place_of = [&](bc_id row) -> const syncer::UniquePosition* {
    auto handed = nodes.find(row);
    const Space::Node* its = handed == nodes.end() ? home.NodeOf(row) : handed->second;
    return its ? &its->position : nullptr;
  };
  for (const Held& each : held) {
    const Space::Node* by = nullptr;
    const bc_id folder = FolderFor(home, each.pin, each.node, by);
    std::vector<bc_id> beside;
    std::vector<size_t> at;
    size_t end = with.rows.size();
    for (size_t i = 0; i < with.rows.size(); ++i) {
      const bc_id in = folder_of(with.rows[i]);
      if (in == folder) {
        beside.push_back(with.rows[i]);
        at.push_back(i);
      }
      if (folder && (with.rows[i] == folder || (in && home.Within(in, folder)))) {
        end = i + 1;
      }
    }
    const size_t index = Among(home, joined, beside, *by, place_of);
    with.rows.insert(with.rows.begin() + (index < at.size() ? at[index] : end), each.tab);
    const bc_id partner = Rejoined(home, joined, with.rows, each.tab, each.split);
    with.folders[each.tab] = partner ? folder_of(partner) : folder;
    nodes[each.tab] = &each.node;
  }
  return with;
}

bc_id TodayFolderOf(const Space& space, bc_id tab) {
  const bc_id folder = space.FolderOf(tab);
  return space.IsTodayFolder(folder) ? folder : 0;
}

std::optional<Place> PlaceOf(const std::vector<bc_id>& rows,
                             const std::map<bc_id, bc_id>& folders,
                             bc_id tab) {
  auto row = std::ranges::find(rows, tab);
  if (row == rows.end()) {
    return std::nullopt;
  }
  auto folder = folders.find(tab);
  return Place{.index = static_cast<size_t>(row - rows.begin()),
               .folder = folder == folders.end() ? 0 : folder->second};
}

Today TodayWith(const Space& home, const std::vector<HeldToday>& held) {
  Today with{.rows = home.today()};
  std::map<bc_id, const Space::Node*> nodes;
  Groups joined;
  const auto folder_of = [&](bc_id row) {
    auto handed = with.folders.find(row);
    return handed == with.folders.end() ? TodayFolderOf(home, row) : handed->second;
  };
  const auto place_of = [&](bc_id row) -> const syncer::UniquePosition* {
    auto handed = nodes.find(row);
    const Space::Node* its = handed == nodes.end() ? home.NodeOf(row) : handed->second;
    return its ? &its->position : nullptr;
  };
  for (const HeldToday& each : held) {
    std::vector<bc_id> beside;
    std::vector<size_t> at;
    for (size_t i = 0; each.folder && i < with.rows.size(); ++i) {
      if (folder_of(with.rows[i]) == each.folder) {
        beside.push_back(with.rows[i]);
        at.push_back(i);
      }
    }
    bc_id folder = home.IsTodayFolder(each.folder) && !beside.empty() ? each.folder : 0;
    size_t row = 0;
    if (folder) {
      const size_t index = Among(home, joined, beside, each.node, place_of);
      row = index < at.size() ? at[index] : at.back() + 1;
    } else {
      row = Among(home, joined, with.rows, each.node, place_of);
      const bc_id above = row > 0 && row < with.rows.size() ? folder_of(with.rows[row - 1]) : 0;
      if (above && folder_of(with.rows[row]) == above) {
        folder = above;
      }
    }
    with.rows.insert(with.rows.begin() + row, each.tab);
    if (const bc_id partner = Rejoined(home, joined, with.rows, each.tab, each.split)) {
      folder = folder_of(partner);
    }
    if (folder) {
      with.folders[each.tab] = folder;
    }
    nodes[each.tab] = &each.node;
  }
  return with;
}

void Put(Space& home,
         bc_id tab,
         const Space::Node& node,
         const std::vector<bc_id>& split,
         const std::optional<Pin>& pin,
         bc_id today_folder) {
  const auto place_of = [&](bc_id row) -> const syncer::UniquePosition* {
    const Space::Node* its = home.NodeOf(row);
    return its ? &its->position : nullptr;
  };
  std::map<bc_id, Space::Node> nodes;
  const std::vector<bc_id> today_folders = home.TodayFolders();
  for (const std::vector<bc_id>* rows : {&home.pinned_rows(), &home.today(), &today_folders}) {
    for (bc_id row : *rows) {
      if (const Space::Node* its = home.NodeOf(row)) {
        nodes[row] = *its;
      }
    }
  }
  if (pin) {
    const Space::Node* by = nullptr;
    const bc_id folder = FolderFor(home, *pin, node, by);
    std::vector<bc_id> beside;
    for (bc_id row : home.pinned_rows()) {
      if (row != tab && home.FolderOf(row) == folder) {
        beside.push_back(row);
      }
    }
    home.Move(tab, true, folder, Among(home, {}, beside, *by, place_of),
              [&](bc_id) { return pin->url; });
  } else if (home.IsTodayFolder(today_folder)) {
    home.Move(tab, false, today_folder,
              Among(home, {}, home.TodayFolderTabs(today_folder), node, place_of),
              [](bc_id) { return GURL(); });
  } else {
    std::vector<bc_id> others = home.today();
    std::erase(others, tab);
    home.Move(tab, false, 0, Among(home, {}, others, node, place_of),
              [](bc_id) { return GURL(); });
  }
  RejoinSplit(home, tab, split);
  if (node.id.is_valid()) {
    nodes[tab] = node;
  } else {
    nodes.erase(tab);
  }
  home.RestoreNodes(home.node(), nodes);
}

}
