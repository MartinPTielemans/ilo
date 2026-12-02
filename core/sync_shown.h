#ifndef BROWSER_CORE_SYNC_SHOWN_H_
#define BROWSER_CORE_SYNC_SHOWN_H_

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/functional/function_ref.h"
#include "base/memory/raw_ref.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "browser_core/sync_spaces.pb.h"
#include "components/sync/model/data_type_local_change_processor.h"
#include "components/sync/model/data_type_store.h"
#include "components/sync/model/entity_change.h"
#include "components/sync/protocol/entity_data.h"

namespace browser_core::sync_spaces {

inline constexpr char kShownPrefix[] = "shown:";
inline constexpr base::TimeDelta kShownRenewal = base::Days(1);
inline constexpr base::TimeDelta kShownForgotten = base::Days(60);
inline constexpr base::TimeDelta kUnheardAtMost = base::Minutes(2);
inline constexpr base::TimeDelta kLeavingAtMost = base::Seconds(3);

using ShownLists = std::map<std::string, sync_spaces_pb::SpaceEntity>;

bool IsShownKey(const std::string& key);
std::string ShownKey(const std::string& device);
std::string DeviceOf(const std::string& key);

std::unique_ptr<syncer::EntityData> DataOf(const sync_spaces_pb::SpaceEntity& entity);
std::optional<sync_spaces_pb::SpaceEntity> ParseShown(const syncer::EntityData& data);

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

class ShownRecords {
 public:
  explicit ShownRecords(syncer::DataTypeLocalChangeProcessor& processor);
  ShownRecords(const ShownRecords&) = delete;
  ShownRecords& operator=(const ShownRecords&) = delete;
  ~ShownRecords();

  const ShownLists& lists() const { return lists_; }
  bool leaving() const { return !left_.is_null(); }

  void Load(const std::string& key, sync_spaces_pb::SpaceEntity list, base::Time now);
  bool Take(const syncer::EntityChange& change,
            syncer::DataTypeStore::WriteBatch& batch,
            base::Time now);
  bool DevicesHeard(base::Time started, const std::vector<std::string>& account);
  std::map<std::string, base::Time> Elsewhere(
      base::FunctionRef<bool(const std::string& device)> ours,
      const std::vector<std::string>& account) const;
  ShownWrite Plan(const std::string& here,
                  base::FunctionRef<bool(const std::string& device)> ours,
                  const std::vector<std::string>& account,
                  std::vector<std::string> tabs,
                  bool used,
                  base::Time now) const;
  void Write(ShownWrite write, syncer::DataTypeStore::WriteBatch& batch);
  void Leave(base::FunctionRef<bool(const std::string& device)> ours,
             syncer::DataTypeStore::WriteBatch& batch,
             base::OnceClosure done);
  void Applied();
  void Clear();
  void Stop();

 private:
  bool Gone(const std::string& device, const std::vector<std::string>& account) const;
  void Unshow(const std::string& key, syncer::DataTypeStore::WriteBatch& batch);
  void Left();

  const raw_ref<syncer::DataTypeLocalChangeProcessor> processor_;
  ShownLists lists_;
  std::map<std::string, base::Time> arrived_;
  std::optional<base::Time> devices_heard_;
  std::vector<std::string> leaving_;
  base::OnceClosure left_;
  base::OneShotTimer leaving_timer_;
};

class Hearing {
 public:
  Hearing(base::RepeatingClosure heard, base::RepeatingClosure ask);
  Hearing(const Hearing&) = delete;
  Hearing& operator=(const Hearing&) = delete;
  ~Hearing();

  bool heard() const { return heard_; }

  void Away();
  void Off();
  void Active(bool active);
  void Downloaded(base::Time started);

 private:
  void Heard();

  base::RepeatingClosure on_heard_;
  base::RepeatingClosure ask_;
  bool heard_ = false;
  bool active_ = false;
  base::Time since_;
  base::OneShotTimer fallback_;
};

}

#endif
