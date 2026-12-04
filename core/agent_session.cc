#include "browser_core/agent_session.h"

#include <map>
#include <optional>
#include <set>
#include <string_view>
#include <utility>
#include <vector>

#include "base/containers/fixed_flat_map.h"
#include "base/containers/fixed_flat_set.h"
#include "base/no_destructor.h"
#include "browser_core/agent_autofill.h"
#include "browser_core/agent_page.h"
#include "browser_core/agent_permissions.h"
#include "browser_core/agent_request.h"
#include "browser_core/agent_tabs_close.h"
#include "browser_core/handed.h"
#include "browser_core/held_page.h"
#include "browser_core/host.h"
#include "browser_core/secure_connections.h"
#include "browser_core/space.h"
#include "browser_core/tab.h"
#include "content/public/browser/web_contents.h"

namespace browser_core {

namespace {

std::map<bc_id, std::string>& Sessions() {
  static base::NoDestructor<std::map<bc_id, std::string>> sessions;
  return *sessions;
}

std::set<bc_id>& Held() {
  static base::NoDestructor<std::set<bc_id>> held;
  return *held;
}

void Blur(bc_id tab) {
  if (content::WebContents* contents = Tab::FromId(tab)) {
    contents->ClearFocusedElement();
  }
}

void StopAgentOn(bc_id tab) {
  AgentPage::SessionEnded(tab);
  CancelAgentRequestsForTab(tab);
}

bool End(bc_id tab, std::optional<std::string_view> agent, int why) {
  auto it = Sessions().find(tab);
  if (it == Sessions().end() || (agent && it->second != *agent)) {
    return false;
  }
  const std::string held = std::move(it->second);
  Sessions().erase(it);
  StopAgentOn(tab);
  if (!Space::AgentMayAct(held, tab)) {
    return false;
  }
  if (Host().agent_session_ended) {
    Host().agent_session_ended(Host().context, held.c_str(), tab, why);
  }
  return true;
}

}

void AgentActed(const std::string& agent, bc_id tab) {
  std::erase_if(Sessions(), [](const auto& session) {
    if (Space::AgentMayAct(session.second, session.first)) {
      return false;
    }
    StopAgentOn(session.first);
    return true;
  });
  if (Sessions().insert_or_assign(tab, agent).second) {
    Blur(tab);
  }
  ThreadActed(agent);
}

bool EndAgentSession(const std::string& agent, bc_id tab, int why) {
  return End(tab, agent, why);
}

size_t EndAgentSessions(const std::string& agent, int why) {
  std::vector<bc_id> tabs;
  for (const auto& [tab, held] : Sessions()) {
    if (held == agent) {
      tabs.push_back(tab);
    }
  }
  size_t ended = 0;
  for (bc_id tab : tabs) {
    if (End(tab, agent, why)) {
      ++ended;
    }
  }
  return ended;
}

bool EndTabSession(bc_id tab, int why) {
  if (Sessions().contains(tab)) {
    return End(tab, std::nullopt, why);
  }
  StopAgentOn(tab);
  return false;
}

std::string RefusedAction(std::string_view action) {
  static constexpr auto kAllowed = base::MakeFixedFlatSet<std::string_view>(
      {"add_to_split", "back", "click", "close_tab", "forward", "hand_off", "list_split",
       "navigate", "pin_tab", "press_key", "read_page", "remove_tab", "request", "screenshot",
       "scroll", "select_option", "separate_tab", "snapshot", "split_tabs", "type", "unpin_tab",
       "upload"});
  static constexpr auto kForbidden = base::MakeFixedFlatMap<std::string_view, std::string_view>({
      {"ad_blocking", "Agents can't change ad blocking. It's the user's, in Site Controls."},
      {"devtools", "Agents get no DevTools or debugging port."},
      {"passwords", "Agents never read passwords, cookies or autofill data."},
      {"profile_settings",
       "Agents can't change a profile's settings. They're the user's, in Settings › Profiles."},
  });
  if (kAllowed.contains(action)) {
    return std::string();
  }
  if (const auto forbidden = kForbidden.find(action); forbidden != kForbidden.end()) {
    return std::string(forbidden->second);
  }
  return "Agents have no action \"" + std::string(action) + "\".";
}

void Hold(bc_id tab) {
  Held().insert(tab);
  held_page::Watch(tab);
  FillForUser(tab);
}

bool HandBack(bc_id tab) {
  if (!Held().erase(tab)) {
    return false;
  }
  held_page::Unwatch(tab);
  handed::BoundHistory(tab);
  handed::PassedOn(tab);
  Blur(tab);
  ClosePrintPreview(Tab::FromId(tab));
  CloseTabDialogs(Tab::FromId(tab));
  LeaveNoHttpWarning(tab);
  return true;
}

bool IsHeld(bc_id tab) {
  return Held().contains(tab);
}

}
