#ifndef BROWSER_CORE_AGENT_REPLY_LIMIT_H_
#define BROWSER_CORE_AGENT_REPLY_LIMIT_H_

#include <cstddef>
#include <optional>
#include <string>
#include <string_view>

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "base/timer/timer.h"

namespace browser_core {

class AgentReplyLimit {
 public:
  static constexpr base::TimeDelta kLimit = base::Seconds(15);

  using Ends =
      base::RepeatingCallback<void(std::string why, std::optional<std::string> unstarted)>;
  explicit AgentReplyLimit(Ends ends);
  AgentReplyLimit(const AgentReplyLimit&) = delete;
  AgentReplyLimit& operator=(const AgentReplyLimit&) = delete;
  ~AgentReplyLimit();

  void Started();
  void Ended();
  void Sent();
  void Replied(size_t owed);
  void DialogShown(std::string_view what);

  bool counting() const { return timer_.IsRunning(); }

 private:
  void Reached();
  void End(std::string why, std::optional<std::string> unstarted);

  const Ends ends_;
  bool working_ = false;
  base::OneShotTimer timer_;
};

}

#endif
