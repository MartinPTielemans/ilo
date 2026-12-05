#ifndef BROWSER_CORE_PAGE_ANSWER_RULE_H_
#define BROWSER_CORE_PAGE_ANSWER_RULE_H_

#include <cstddef>
#include <optional>
#include <vector>

#include "base/time/time.h"

namespace browser_core::page_answer_rule {

inline constexpr base::TimeDelta kWaitFor = base::Milliseconds(250);

struct Key {
  base::TimeTicks time;
  int code = 0;

  friend bool operator==(const Key&, const Key&) = default;
};

class Wait {
 public:
  void Ask(Key key);

  void Answered(Key key);

  bool GiveUp();

  bool Late(Key key);

  void Forget();

 private:
  static constexpr size_t kGivenUpKept = 8;

  std::optional<Key> asked_;
  std::vector<Key> given_up_;
};

}

#endif
