#ifndef BROWSER_CORE_AGENT_CLOSE_RULE_H_
#define BROWSER_CORE_AGENT_CLOSE_RULE_H_

#include <optional>

namespace browser_core {

class AgentCloseAsk {
 public:
  enum class Answer {
    kClosed,
    kAsks,
    kStays,
  };

  struct Step {
    bool close = false;
    std::optional<Answer> answer;
  };

  Step PageAnswered(bool proceed);
  Step Navigated();
  Step RendererGone();
  Step TimedOut();
  Step Closing(bool users);
  Step StillThere();
  Step PageGone(bool tab_stays);

 private:
  Step Answering(Answer answer);

  bool agreed_ = false;
  bool answered_ = false;
};

struct AgentArchive {
  bool handed = false;
  bool held = false;
  bool pinned = false;
  bool asks = false;
  bool discard = false;

  enum class Does {
    kRefused,
    kPinned,
    kAsks,
    kArchives,
  };
  Does What() const;

  enum class Came {
    kStaysHanded,
    kReturned,
    kArchived,
  };
  static Came After(bool returned, bool gone);
};

}

#endif
