#include "browser_core/sync_trouble.h"

#include "base/strings/string_number_conversions.h"
#include "components/sync/engine/polling_constants.h"

namespace browser_core::sync_trouble {

namespace {

constexpr base::TimeDelta kLasting = base::Minutes(2);
constexpr int kLastingCycles = 3;
constexpr base::TimeDelta kLongestRetryWait = syncer::kMaxBackoffTime;

int Trouble(const syncer::SyncerError& error, const Refused& refused) {
  using Type = syncer::SyncerError::Type;
  switch (error.type()) {
    case Type::kSuccess:
      return BC_SYNC_TROUBLE_NONE;
    case Type::kNetworkError:
      return BC_SYNC_TROUBLE_OFFLINE;
    case Type::kHttpError:
      return error.GetHttpErrorOrDie() == net::HTTP_UNAUTHORIZED ? BC_SYNC_TROUBLE_SIGN_IN
                                                                 : BC_SYNC_TROUBLE_SERVER;
    case Type::kProtocolError:
      switch (error.GetProtocolErrorOrDie()) {
        case syncer::THROTTLED:
          return BC_SYNC_TROUBLE_THROTTLED;
        case syncer::CONFLICT:
          return BC_SYNC_TROUBLE_NONE;
        case syncer::INVALID_MESSAGE:
        case syncer::TRANSIENT_ERROR:
          return refused.count() ? BC_SYNC_TROUBLE_REFUSED : BC_SYNC_TROUBLE_SERVER;
        default:
          return BC_SYNC_TROUBLE_SERVER;
      }
    case Type::kProtocolViolationError:
      return BC_SYNC_TROUBLE_SERVER;
  }
  return BC_SYNC_TROUBLE_SERVER;
}

}

syncer::DataTypeSet Answered(const base::DictValue& response) {
  syncer::DataTypeSet answered;
  const base::ListValue* markers =
      response.FindListByDottedPath("proto.get_updates.new_progress_marker");
  if (!markers) {
    return answered;
  }
  for (const base::Value& each : *markers) {
    const base::DictValue* marker = each.GetIfDict();
    const std::string* id = marker ? marker->FindString("data_type_id") : nullptr;
    for (syncer::DataType type : {syncer::ILO_SPACE, syncer::DEVICE_INFO}) {
      if (id && *id == base::NumberToString(syncer::GetSpecificsFieldNumberFromDataType(type))) {
        answered.Put(type);
      }
    }
  }
  return answered;
}

int KindOfField(std::string_view field) {
  if (field == "ilo_space") {
    return BC_SYNC_KIND_SPACES;
  }
  if (field == "bookmark") {
    return BC_SYNC_KIND_BOOKMARKS;
  }
  if (field == "password" || field == "incoming_password_sharing_invitation" ||
      field == "outgoing_password_sharing_invitation") {
    return BC_SYNC_KIND_PASSWORDS;
  }
  if (field == "session") {
    return BC_SYNC_KIND_OPEN_TABS;
  }
  if (field == "ilo_setting" || field == "preference" || field == "priority_preference") {
    return BC_SYNC_KIND_SETTINGS;
  }
  if (field == "extension" || field == "extension_setting") {
    return BC_SYNC_KIND_EXTENSIONS;
  }
  return BC_SYNC_KIND_OTHER;
}

void Refused::Add(int kind) {
  kind_ = count_ == 0 || kind == kind_ ? kind : BC_SYNC_KIND_OTHER;
  ++count_;
}

int Classify(const syncer::SyncerError& download,
             const syncer::SyncerError& commit,
             const Refused& refused) {
  const int downloaded = Trouble(download, refused);
  return downloaded != BC_SYNC_TROUBLE_NONE ? downloaded : Trouble(commit, refused);
}

int FailedRefresh(int status) {
  return status == 0 ? BC_SYNC_TROUBLE_OFFLINE : BC_SYNC_TROUBLE_SERVER;
}

bool Cycles::Ended(int trouble, const Refused& refused, base::Time started, base::Time ended) {
  const int was = shown_;
  const base::Time was_since = since_;
  const Refused was_refused = refused_;
  if (trouble == BC_SYNC_TROUBLE_NONE || trouble == BC_SYNC_TROUBLE_THROTTLED) {
    failed_ = 0;
    shown_ = trouble;
    since_ = base::Time();
    refused_ = Refused();
  } else {
    if (failed_ > 0 &&
        (started - last_ > kLongestRetryWait || ended - started > kLongestRetryWait)) {
      failed_ = 0;
    }
    if (failed_++ == 0) {
      first_ = ended;
    }
    last_ = ended;
    if (failed_ >= kLastingCycles || ended - first_ >= kLasting) {
      shown_ = trouble;
      since_ = first_;
      refused_ = trouble == BC_SYNC_TROUBLE_REFUSED ? refused : Refused();
    }
  }
  return shown_ != was || since_ != was_since || refused_.count() != was_refused.count() ||
         refused_.kind() != was_refused.kind();
}

void Cycles::Reset() {
  *this = Cycles();
}

void Cycles::Read(bc_sync_activity* activity) const {
  activity->trouble = shown_;
  activity->since = since_.is_null() ? 0 : since_.InMillisecondsFSinceUnixEpoch();
  activity->refused = shown_ == BC_SYNC_TROUBLE_REFUSED ? refused_.count() : 0;
  activity->refused_kind = shown_ == BC_SYNC_TROUBLE_REFUSED ? refused_.kind() : 0;
}

}
