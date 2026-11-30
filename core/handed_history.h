#ifndef BROWSER_CORE_HANDED_HISTORY_H_
#define BROWSER_CORE_HANDED_HISTORY_H_

#include <cstdint>
#include <map>
#include <set>
#include <vector>

namespace browser_core::handed_history {

class Bound {
 public:
  void Set(const std::vector<int>& entries, int current);

  bool MayGoTo(int entry, bool held, bool from_page) const;

 private:
  std::set<int> users_;
};

class Bounds {
 public:
  void Set(uint64_t tab, const std::vector<int>& entries, int current);

  bool Has(uint64_t tab) const;

  bool MayGoTo(uint64_t tab, int entry, bool held, bool from_page) const;

  bool Free(uint64_t tab);

 private:
  std::map<uint64_t, Bound> bound_;
};

}

#endif
