#ifndef BROWSER_CORE_DIALOG_TAKE_BACK_RULE_H_
#define BROWSER_CORE_DIALOG_TAKE_BACK_RULE_H_

#include <cstdint>

namespace browser_core::dialog_take_back_rule {

class Turns {
 public:
  uint64_t Took() { return ++last_; }
  bool Holds(uint64_t turn) const { return turn == last_; }

 private:
  uint64_t last_ = 0;
};

}

#endif
