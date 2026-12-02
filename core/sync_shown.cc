#include "browser_core/sync_shown.h"

#include <algorithm>
#include <utility>

#include "base/strings/string_util.h"

namespace browser_core::sync_spaces {

using Entity = sync_spaces_pb::SpaceEntity;

bool IsShownKey(const std::string& key) {
  return key.size() > sizeof(kShownPrefix) - 1 && base::StartsWith(key, kShownPrefix);
}

std::string ShownKey(const std::string& device) {
  return kShownPrefix + device;
}

std::string DeviceOf(const std::string& key) {
  return IsShownKey(key) ? key.substr(sizeof(kShownPrefix) - 1) : std::string();
}

Entity ShownList(const std::string& device, std::vector<std::string> tabs, base::Time now) {
  std::ranges::sort(tabs);
  tabs.erase(std::unique(tabs.begin(), tabs.end()), tabs.end());
  Entity list;
  list.set_id(ShownKey(device));
  list.set_seen(now.ToTimeT());
  for (std::string& tab : tabs) {
    list.add_shown(std::move(tab));
  }
  return list;
}

Entity Received(Entity list, base::Time now) {
  list.set_seen(std::min<int64_t>(list.seen(), now.ToTimeT()));
  return list;
}

ShownWrite WriteShown(const ShownLists& lists,
                      const std::string& here,
                      base::FunctionRef<bool(const std::string& device)> ours,
                      std::vector<std::string> tabs,
                      base::Time now) {
  ShownWrite write;
  if (here.empty()) {
    return write;
  }
  const std::string key = ShownKey(here);
  for (const auto& [each, list] : lists) {
    if (each != key && IsShownKey(each) && ours(DeviceOf(each))) {
      write.deleted.push_back(each);
    }
  }
  auto written = lists.find(key);
  if (tabs.empty()) {
    if (written != lists.end()) {
      write.deleted.push_back(key);
    }
    return write;
  }
  Entity wanted = ShownList(here, std::move(tabs), now);
  if (written == lists.end() ||
      !std::equal(written->second.shown().begin(), written->second.shown().end(),
                  wanted.shown().begin(), wanted.shown().end()) ||
      base::Time::FromTimeT(written->second.seen()) + kShownRenewal <= now) {
    write.put = std::move(wanted);
  }
  return write;
}

std::map<std::string, base::Time> ShownElsewhere(
    const ShownLists& lists,
    base::FunctionRef<bool(const std::string& device)> elsewhere) {
  std::map<std::string, base::Time> tabs;
  for (const auto& [key, list] : lists) {
    if (!IsShownKey(key) || !elsewhere(DeviceOf(key))) {
      continue;
    }
    const base::Time since = base::Time::FromTimeT(list.seen());
    for (const std::string& tab : list.shown()) {
      auto [it, added] = tabs.try_emplace(tab, since);
      if (!added) {
        it->second = std::max(it->second, since);
      }
    }
  }
  return tabs;
}

}
