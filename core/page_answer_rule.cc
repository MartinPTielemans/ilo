#include "browser_core/page_answer_rule.h"

#include <algorithm>
#include <utility>

namespace browser_core::page_answer_rule {

void Wait::Ask(Key key) {
  asked_ = key;
}

void Wait::Answered(Key key) {
  if (asked_ == key) {
    asked_.reset();
  }
}

bool Wait::GiveUp() {
  if (!asked_) {
    return false;
  }
  if (given_up_.size() == kGivenUpKept) {
    given_up_.erase(given_up_.begin());
  }
  given_up_.push_back(*std::exchange(asked_, std::nullopt));
  return true;
}

bool Wait::Late(Key key) {
  auto late = std::ranges::find(given_up_, key);
  if (late == given_up_.end()) {
    return false;
  }
  given_up_.erase(late);
  return true;
}

void Wait::Forget() {
  asked_.reset();
}

}
