#include "browser_core/protected_move_rule.h"

#include <algorithm>

namespace browser_core {

ProtectedAnswer AnswerProtectedAsk(const ProtectedAsk& ask) {
  if (!ask.allowed || ask.preview || ask.kept_in_chromium || !ask.own_site) {
    return ProtectedAnswer::kNote;
  }
  if (!UsersPressLast(ask.now, ask.users_input, ask.agents_input)) {
    return ProtectedAnswer::kNote;
  }
  if (ask.capturing) {
    return ProtectedAnswer::kAskCapturing;
  }
  if (ask.typed || ask.asks_before_leaving) {
    return ProtectedAnswer::kAskTyped;
  }
  return ProtectedAnswer::kMove;
}

bool UsersPressLast(base::TimeTicks now,
                    base::TimeTicks users_input,
                    base::TimeTicks agents_input) {
  return !users_input.is_null() && users_input <= now && now - users_input <= kPressLifespan &&
         (agents_input.is_null() || users_input > agents_input);
}

void DocumentPresses::Users(int64_t document,
                            base::TimeTicks at,
                            std::optional<base::TimeTicks> key) {
  if (users_.size() == kKept) {
    users_.pop_front();
  }
  users_.push_back({document, at, key});
}

void DocumentPresses::Agents(int64_t document, base::TimeTicks at) {
  agents_ = {document, at, std::nullopt};
}

void DocumentPresses::TakenBack(base::TimeTicks key) {
  users_.erase(std::remove_if(users_.begin(), users_.end(),
                              [key](const Press& press) { return press.key == key; }),
               users_.end());
}

void DocumentPresses::Fill(int64_t document, ProtectedAsk& ask) const {
  ask.users_input = !users_.empty() && users_.back().document == document ? users_.back().at
                                                                          : base::TimeTicks();
  ask.agents_input = agents_.document == document ? agents_.at : base::TimeTicks();
}

bool DocumentPresses::UsersLast(int64_t document, base::TimeTicks now) const {
  ProtectedAsk ask;
  Fill(document, ask);
  return UsersPressLast(now, ask.users_input, ask.agents_input);
}
}
