#include "browser_core/sync_shown.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "base/strings/string_util.h"
#include "base/task/sequenced_task_runner.h"
#include "components/sync/base/deletion_origin.h"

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

std::unique_ptr<syncer::EntityData> DataOf(const Entity& entity) {
  auto data = std::make_unique<syncer::EntityData>();
  data->specifics.mutable_ilo_space()->set_entity(entity.SerializeAsString());
  data->name = entity.id();
  return data;
}

std::optional<Entity> ParseShown(const syncer::EntityData& data) {
  Entity list;
  if (!data.specifics.has_ilo_space() ||
      !list.ParseFromString(data.specifics.ilo_space().entity()) || !IsShownKey(list.id())) {
    return std::nullopt;
  }
  return list;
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

bool Gone(base::Time arrived, std::optional<base::Time> devices_heard, bool listed) {
  return !listed && devices_heard && *devices_heard > arrived;
}

ShownWrite WriteShown(const ShownLists& lists,
                      const std::string& here,
                      base::FunctionRef<bool(const std::string& device)> ours,
                      base::FunctionRef<bool(const std::string& device)> gone,
                      std::vector<std::string> tabs,
                      bool used,
                      base::Time now) {
  ShownWrite write;
  if (here.empty()) {
    return write;
  }
  const std::string key = ShownKey(here);
  for (const auto& [each, list] : lists) {
    if (each == key || !IsShownKey(each)) {
      continue;
    }
    const std::string device = DeviceOf(each);
    if (ours(device) ||
        (gone(device) && base::Time::FromTimeT(list.seen()) + kShownForgotten <= now)) {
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
  if (written != lists.end() && !used) {
    wanted.set_seen(written->second.seen());
  }
  if (written == lists.end() ||
      !std::equal(written->second.shown().begin(), written->second.shown().end(),
                  wanted.shown().begin(), wanted.shown().end()) ||
      (used && base::Time::FromTimeT(written->second.seen()) + kShownRenewal <= now)) {
    write.put = std::move(wanted);
  }
  return write;
}

std::vector<std::string> ShownByUs(const ShownLists& lists,
                                   base::FunctionRef<bool(const std::string& device)> ours) {
  std::vector<std::string> keys;
  for (const auto& [key, list] : lists) {
    if (IsShownKey(key) && ours(DeviceOf(key))) {
      keys.push_back(key);
    }
  }
  return keys;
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

ShownRecords::ShownRecords(syncer::DataTypeLocalChangeProcessor& processor)
    : processor_(processor) {}

ShownRecords::~ShownRecords() = default;

void ShownRecords::Load(const std::string& key, Entity list, base::Time now) {
  lists_[key] = std::move(list);
  arrived_[key] = now;
}

bool ShownRecords::Take(const syncer::EntityChange& change,
                        syncer::DataTypeStore::WriteBatch& batch,
                        base::Time now) {
  const std::string& key = change.storage_key();
  if (!IsShownKey(key)) {
    return false;
  }
  if (change.type() == syncer::EntityChange::ACTION_DELETE) {
    lists_.erase(key);
    arrived_.erase(key);
    batch.DeleteData(key);
  } else if (std::optional<Entity> list = ParseShown(change.data())) {
    const Entity& kept = lists_[key] = Received(*std::move(list), now);
    arrived_[key] = now;
    batch.WriteData(key, kept.SerializeAsString());
  }
  return true;
}

bool ShownRecords::DevicesHeard(base::Time started, const std::vector<std::string>& account) {
  const std::optional<base::Time> before = devices_heard_;
  devices_heard_ = before ? std::max(*before, started) : started;
  return std::ranges::any_of(lists_, [&](const auto& each) {
    auto arrived = arrived_.find(each.first);
    const base::Time at = arrived != arrived_.end() ? arrived->second : base::Time();
    const bool listed = std::ranges::contains(account, DeviceOf(each.first));
    return sync_spaces::Gone(at, devices_heard_, listed) != sync_spaces::Gone(at, before, listed);
  });
}

std::map<std::string, base::Time> ShownRecords::Elsewhere(
    base::FunctionRef<bool(const std::string& device)> ours,
    const std::vector<std::string>& account) const {
  return ShownElsewhere(lists_, [&](const std::string& device) {
    return !ours(device) && !Gone(device, account);
  });
}

ShownWrite ShownRecords::Plan(const std::string& here,
                              base::FunctionRef<bool(const std::string& device)> ours,
                              const std::vector<std::string>& account,
                              std::vector<std::string> tabs,
                              bool used,
                              base::Time now) const {
  return WriteShown(
      lists_, here, ours, [&](const std::string& device) { return Gone(device, account); },
      std::move(tabs), used, now);
}

void ShownRecords::Write(ShownWrite write, syncer::DataTypeStore::WriteBatch& batch) {
  for (const std::string& key : write.deleted) {
    Unshow(key, batch);
  }
  if (write.put) {
    const std::string key = write.put->id();
    processor_->Put(key, DataOf(*write.put), batch.GetMetadataChangeList());
    batch.WriteData(key, write.put->SerializeAsString());
    lists_[key] = *std::move(write.put);
  }
}

void ShownRecords::Leave(base::FunctionRef<bool(const std::string& device)> ours,
                         syncer::DataTypeStore::WriteBatch& batch,
                         base::OnceClosure done) {
  std::vector<std::string> keys = ShownByUs(lists_, ours);
  if (keys.empty()) {
    std::move(done).Run();
    return;
  }
  for (const std::string& key : keys) {
    Unshow(key, batch);
  }
  leaving_ = std::move(keys);
  left_ = std::move(done);
  leaving_timer_.Start(FROM_HERE, kLeavingAtMost,
                       base::BindOnce(&ShownRecords::Left, base::Unretained(this)));
}

void ShownRecords::Applied() {
  if (leaving() && std::ranges::none_of(leaving_, [&](const std::string& key) {
        return processor_->IsEntityUnsynced(key);
      })) {
    Left();
  }
}

void ShownRecords::Clear() {
  lists_.clear();
  arrived_.clear();
  devices_heard_.reset();
  Left();
}

void ShownRecords::Stop() {
  leaving_timer_.Stop();
  leaving_.clear();
  left_.Reset();
}

bool ShownRecords::Gone(const std::string& device, const std::vector<std::string>& account) const {
  auto arrived = arrived_.find(ShownKey(device));
  return sync_spaces::Gone(arrived != arrived_.end() ? arrived->second : base::Time(),
                           devices_heard_, std::ranges::contains(account, device));
}

void ShownRecords::Unshow(const std::string& key, syncer::DataTypeStore::WriteBatch& batch) {
  processor_->Delete(key, syncer::DeletionOrigin::Unspecified(), batch.GetMetadataChangeList());
  batch.DeleteData(key);
  lists_.erase(key);
  arrived_.erase(key);
}

void ShownRecords::Left() {
  leaving_timer_.Stop();
  leaving_.clear();
  if (left_) {
    base::SequencedTaskRunner::GetCurrentDefault()->PostTask(FROM_HERE, std::move(left_));
  }
}

Hearing::Hearing(base::RepeatingClosure heard, base::RepeatingClosure ask)
    : on_heard_(std::move(heard)), ask_(std::move(ask)) {}

Hearing::~Hearing() = default;

void Hearing::Away() {
  heard_ = false;
  since_ = base::Time::Now();
  fallback_.Start(FROM_HERE, kUnheardAtMost,
                  base::BindOnce(&Hearing::Heard, base::Unretained(this)));
  if (active_) {
    ask_.Run();
  }
}

void Hearing::Off() {
  Heard();
}

void Hearing::Active(bool active) {
  const bool started = active && !active_;
  active_ = active;
  if (started && !heard_) {
    ask_.Run();
  }
}

void Hearing::Downloaded(base::Time started) {
  if (!heard_ && started >= since_) {
    Heard();
  }
}

void Hearing::Heard() {
  fallback_.Stop();
  if (!heard_) {
    heard_ = true;
    on_heard_.Run();
  }
}

}
