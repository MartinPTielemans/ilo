#ifndef BROWSER_CORE_HANDED_PLACE_H_
#define BROWSER_CORE_HANDED_PLACE_H_

#include <cstddef>
#include <vector>

namespace browser_core::handed_place {

struct Row {
  bool before = false;
  bool joined_above = false;
};

size_t Among(const std::vector<Row>& today);

size_t InSplit(const std::vector<bool>& was_before);

size_t InFolder(const std::vector<bool>& still_there);

struct Tile {
  bool favorite = false;
  bool same_profile = false;
};

bool OnItsTile(const Tile& tile);

bool KeepsATile(bool named, bool favorite);

bool CloseGivesBack(bool handed, bool with_agent);

}

#endif
