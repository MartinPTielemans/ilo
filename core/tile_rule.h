#ifndef BROWSER_CORE_TILE_RULE_H_
#define BROWSER_CORE_TILE_RULE_H_

#include <cstdint>

#include "base/containers/flat_map.h"
#include "base/containers/flat_set.h"

namespace browser_core {

class TileRule {
 public:
  enum class Shown {
    kNew,
    kFramed,
    kMoved,
    kUsersTab,
    kWindowShows,
    kCardShows,
    kNoPlatform,
    kNoView,
  };

  Shown Show(uint64_t tab, const void* view, bool agent_tab, bool window_shows, bool platform_can);

  const void* End(uint64_t tab);

  const void* ShowInCard(uint64_t tab);

  const void* Left(uint64_t tab);

  void SetTakesWheel(uint64_t tab, bool takes_wheel);
  bool TakesWheel(uint64_t tab) const;

  bool Parked(uint64_t tab) const;

  bool Holds(uint64_t tab) const;

  bool InTile(uint64_t tab) const;
  bool HoldsDialog(uint64_t tab, bool agent_tab, bool held) const;

  bool KeepsCrashed(uint64_t tab, bool window_shows) const;

  static const char* Name(Shown shown);

 private:
  const void* Take(uint64_t tab);

  base::flat_map<uint64_t, const void*> views_;
  base::flat_set<uint64_t> cards_;
  base::flat_set<uint64_t> parked_;
  base::flat_set<uint64_t> wheels_;
};

}

#endif
