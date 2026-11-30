#ifndef BROWSER_CORE_SPLIT_VIEW_H_
#define BROWSER_CORE_SPLIT_VIEW_H_

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "browser_core/public/browser_core.h"

namespace browser_core {

struct SplitView {
  std::vector<bc_id> tabs;
  bool stacked = false;
  std::vector<double> shares;
  bc_id expanded = 0;
  std::string name;
  std::string icon;
  bc_id focused = 0;
};

SplitView* SplitHolding(std::vector<SplitView>& splits, bc_id tab);
const SplitView* SplitHolding(const std::vector<SplitView>& splits, bc_id tab);

std::optional<std::vector<double>> ScaledShares(std::vector<double> shares, size_t count);

std::vector<std::vector<bc_id>> SplitsIn(const std::vector<bc_id>& list,
                                         const std::map<bc_id, int64_t>& key);

std::vector<bc_id> Gathered(const std::vector<bc_id>& list, const std::map<bc_id, int64_t>& key);

struct FavoriteUnit {
  std::vector<bc_id> tabs;
  std::vector<std::string> urls;
  int rank = 0;
};

std::vector<FavoriteUnit> MergeUnits(const std::vector<std::vector<FavoriteUnit>>& lists,
                                     std::vector<bc_id>& losers);

}

#endif
