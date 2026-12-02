#ifndef BROWSER_CORE_SYNC_SHOWN_H_
#define BROWSER_CORE_SYNC_SHOWN_H_

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/functional/function_ref.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "browser_core/sync_spaces.pb.h"

namespace browser_core::sync_spaces {

inline constexpr char kShownPrefix[] = "shown:";
inline constexpr base::TimeDelta kShownRenewal = base::Days(1);
inline constexpr base::TimeDelta kShownForgotten = base::Days(60);
inline constexpr base::TimeDelta kUnheardAtMost = base::Minutes(2);

using ShownLists = std::map<std::string, sync_spaces_pb::SpaceEntity>;

bool IsShownKey(const std::string& key);
std::string ShownKey(const std::string& device);
std::string DeviceOf(const std::string& key);

sync_spaces_pb::SpaceEntity ShownList(const std::string& device,
                                      std::vector<std::string> tabs,
                                      base::Time now);
sync_spaces_pb::SpaceEntity Received(sync_spaces_pb::SpaceEntity list, base::Time now);

bool Gone(base::Time arrived, std::optional<base::Time> devices_heard, bool listed);

struct ShownWrite {
  std::vector<std::string> deleted;
  std::optional<sync_spaces_pb::SpaceEntity> put;

  bool empty() const { return deleted.empty() && !put; }
};

ShownWrite WriteShown(const ShownLists& lists,
                      const std::string& here,
                      base::FunctionRef<bool(const std::string& device)> ours,
                      base::FunctionRef<bool(const std::string& device)> gone,
                      std::vector<std::string> tabs,
                      bool used,
                      base::Time now);

std::vector<std::string> ShownByUs(const ShownLists& lists,
                                   base::FunctionRef<bool(const std::string& device)> ours);

std::map<std::string, base::Time> ShownElsewhere(
    const ShownLists& lists,
    base::FunctionRef<bool(const std::string& device)> elsewhere);

class Hearing {
 public:
  explicit Hearing(base::RepeatingClosure heard);
  ~Hearing();

  bool heard() const { return heard_; }

  void Away();
  void Downloaded(base::Time started);

 private:
  void Heard();

  base::RepeatingClosure on_heard_;
  bool heard_ = false;
  base::Time since_;
  base::OneShotTimer fallback_;
};

}

#endif
