#ifndef BROWSER_CORE_CLOSING_WAY_BACK_H_
#define BROWSER_CORE_CLOSING_WAY_BACK_H_

#include <cstdint>
#include <map>
#include <optional>

namespace browser_core {

class ClosingWayBack {
 public:
  ClosingWayBack();
  ~ClosingWayBack();

  void Closing(uint64_t tab);
  bool IsClosing(uint64_t tab) const;
  void Left(uint64_t tab, uint64_t next);
  void Stayed(uint64_t tab);
  uint64_t Closed(uint64_t tab, uint64_t next);

 private:
  std::map<uint64_t, std::optional<uint64_t>> closing_;
};

}

#endif
