#include "browser_core/handed_history.h"

namespace browser_core::handed_history {

void Bound::Set(const std::vector<int>& entries, int current) {
  users_ = std::set<int>(entries.begin(), entries.end());
  users_.erase(current);
}

bool Bound::MayGoTo(int entry, bool held, bool from_page) const {
  return (held && !from_page) || !users_.contains(entry);
}

void Bounds::Set(uint64_t tab, const std::vector<int>& entries, int current) {
  bound_[tab].Set(entries, current);
}

bool Bounds::Has(uint64_t tab) const {
  return bound_.contains(tab);
}

bool Bounds::MayGoTo(uint64_t tab, int entry, bool held, bool from_page) const {
  const auto bound = bound_.find(tab);
  return bound == bound_.end() || bound->second.MayGoTo(entry, held, from_page);
}

bool Bounds::Free(uint64_t tab) {
  return bound_.erase(tab) > 0;
}

}
