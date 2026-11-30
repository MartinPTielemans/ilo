#ifndef BROWSER_CORE_SECURE_CONNECTIONS_RULE_H_
#define BROWSER_CORE_SECURE_CONNECTIONS_RULE_H_

#include <cstdint>

#include "browser_core/agent_space_rule.h"

namespace browser_core::secure_connections_rule {

enum class Mode {
  kOff,
  kBalanced,
  kStrict,
};

bool IsOn(Mode mode);

Mode After(Mode now, bool on);

bool NoWarning(const agent_space_rule::Tab& tab);

enum class PutBack {
  kBack,
  kClosed,
};
PutBack PutBackTo(bool has_a_page_behind);

inline constexpr char kEntryAction[] = "open_page";
inline constexpr char kEntryReason[] = "not_secure";

inline constexpr char kHandedBackAction[] = "handed_back_page";

struct Asked {
  int64_t load = 0;
  bool opened = false;
};

struct Started {
  bool asked = false;
  uint64_t tab = 0;
  int64_t load = 0;
};

void Ask(Started& kept);

void Keep(Started& kept, uint64_t tab, int64_t load);

int64_t TakeFor(Started& kept, uint64_t tab);

Asked TakenBy(Asked& kept, bool waits);

bool AskedFor(const Asked& asked, int64_t taken);

const char* NotOpened(bool opened);

struct Running {
  bool went = false;
  bool waits = false;
  Asked asked;
};

enum class AtClose {
  kTabEnded,
  kWent,
  kWentOn,
};

AtClose ToldAtClose(bool closed_as_not_secure, bool running, const Running& job);

inline constexpr char kClosedAnswer[] = R"({"closed":"not_secure"})";

}

#endif
