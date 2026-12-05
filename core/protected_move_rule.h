#ifndef BROWSER_CORE_PROTECTED_MOVE_RULE_H_
#define BROWSER_CORE_PROTECTED_MOVE_RULE_H_

#include <cstdint>
#include <optional>

#include "base/containers/circular_deque.h"
#include "base/time/time.h"

namespace browser_core {

inline constexpr base::TimeDelta kPressLifespan = base::Seconds(5);

struct ProtectedAsk {
  base::TimeTicks now;
  base::TimeTicks users_input;
  base::TimeTicks agents_input;
  bool allowed = false;
  bool preview = false;
  bool kept_in_chromium = false;
  bool own_site = false;
  bool typed = false;
  bool asks_before_leaving = false;
  bool capturing = false;
};

enum class ProtectedAnswer {
  kNote,
  kMove,
  kAskTyped,
  kAskCapturing,
};

class DocumentPresses {
 public:
  void Users(int64_t document, base::TimeTicks at, std::optional<base::TimeTicks> key);
  void Agents(int64_t document, base::TimeTicks at);
  void TakenBack(base::TimeTicks key);
  void Fill(int64_t document, ProtectedAsk& ask) const;
  bool UsersLast(int64_t document, base::TimeTicks now) const;

 private:
  struct Press {
    int64_t document = 0;
    base::TimeTicks at;
    std::optional<base::TimeTicks> key;
  };
  static constexpr size_t kKept = 4;
  base::circular_deque<Press> users_;
  Press agents_;
};

ProtectedAnswer AnswerProtectedAsk(const ProtectedAsk& ask);

// The page's last press is the user's: within kPressLifespan of |now|, as a page's transient
// activation is, and after any of an agent's.
bool UsersPressLast(base::TimeTicks now, base::TimeTicks users_input, base::TimeTicks agents_input);
}

#endif
