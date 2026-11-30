#ifndef BROWSER_CORE_AGENT_SPACE_RULE_H_
#define BROWSER_CORE_AGENT_SPACE_RULE_H_

#include <stddef.h>
#include <stdint.h>

#include <string>
#include <string_view>
#include <vector>

#include "base/functional/callback.h"

namespace browser_core::agent_space_rule {

struct Tab {
  bool agents = false;
  bool held = false;
};

enum class Ask {
  kPaste,
  kCopy,
  kFilePicker,
  kDevice,
  kLinkPreview,
  kPictureInPicture,
  kAutoplay,
};

bool Refuses(Ask ask, const Tab& tab);

bool MenuHasLinkPreviewRow(bool web_link, const Tab& tab);

struct Opened {
  bool made_for_a_space = false;
  bool its_space_is_there = false;
  bool opener_in_users_space = false;
  bool window_shows_users_space = false;
  bool profile_has_users_space = false;
};

enum class Listed {
  kInTheSpaceItWasMadeFor,
  kInItsOpenersSpace,
  kInTheSpaceShown,
  kInTheUsersFirstSpace,
  kClosed,
};

Listed ListedIn(const Opened& opened);

struct Candidate {
  bool agents = false;
  bool a_windows_own = false;
  bool of_the_tabs_profile = false;
};

bool TakesATabWithNowhereElse(const Candidate& space);

struct AgentSpace {
  std::string_view agent;
  std::string_view profile;
};

int AgentSpaceIn(const std::vector<AgentSpace>& spaces,
                 std::string_view agent,
                 std::string_view profile);

enum class Session {
  kNone,
  kProfiles,
  kPrivate,
};

enum class Making {
  kMakes,
  kGivesItsOwn,
  kRefuses,
};

Making MakingIn(Session has, Session asked);

struct HostWindow {
  bool private_window = false;
  bool own = false;
  bool closing = false;
  bool of_the_profile = false;
  bool shows_the_space = false;
};

int HostIn(const std::vector<HostWindow>& windows, Session session);

struct PrivateMove {
  bool to_agents = false;
  bool to_private_window = false;
  bool same_profile = false;
  bool session_runs = false;
};

bool MovesOutOfPrivate(const PrivateMove& move);

bool AgentHas(std::string_view agent, std::string_view holder);

struct PrivateGiveBack {
  bool from_private_window = false;
  bool to_private_agents = false;
  bool same_profile = false;
  bool session_runs = false;
};

bool MovesIntoPrivate(const PrivateGiveBack& move);

bool OpensIn(std::string_view profile, std::string_view given);

struct PickCandidate {
  uint64_t profile = 0;
  size_t order = 0;
  bool loaded = false;
  bool private_session = false;
  int64_t last_visit = 0;
};

uint64_t Picked(const std::vector<PickCandidate>& candidates);

std::vector<std::string> PickHosts(std::string_view host, std::string_view site);

class PickAnswer {
 public:
  explicit PickAnswer(base::OnceCallback<void(int64_t)> answer);
  ~PickAnswer();
  PickAnswer(const PickAnswer&) = delete;
  PickAnswer& operator=(const PickAnswer&) = delete;

  void Answer(int64_t last_visit);

 private:
  base::OnceCallback<void(int64_t)> answer_;
};

}

#endif
