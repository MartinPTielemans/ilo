#ifndef BROWSER_CORE_HANDED_GIVE_RULE_H_
#define BROWSER_CORE_HANDED_GIVE_RULE_H_

namespace browser_core::handed_give_rule {

struct Tab {
  bool users = false;
  bool to_agent = false;
  bool same_profile = false;
  bool live_folder = false;
  bool favorite_split = false;
  bool stands_in = false;
  bool web_page = false;
  bool system_page = false;
  bool camera = false;
  bool microphone = false;
  bool screen = false;
  bool permission_asked = false;
  bool dialog = false;
  bool saved_login = false;
  bool device = false;
  bool files = false;
};

bool MayGive(const Tab& tab);

}

#endif
