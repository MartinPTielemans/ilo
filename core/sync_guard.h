#ifndef BROWSER_CORE_SYNC_GUARD_H_
#define BROWSER_CORE_SYNC_GUARD_H_

#include <optional>
#include <string>

#include "browser_core/sync_words.h"
#include "components/sync/base/data_type.h"
#include "components/sync/base/passphrase_enums.h"
#include "components/sync/engine/commit_and_get_updates_types.h"

namespace sync_pb {
class SyncEntity;
}

namespace browser_core {

bool HoldSyncCommit(syncer::DataType type, bool encrypted, syncer::PassphraseType passphrase);

std::string SyncDeviceLabel(const std::string& model);

void TrimSyncCommit(syncer::DataType type, syncer::CommitRequestDataList& commit);

bool SyncCommitIsCiphertext(syncer::DataType type, const syncer::CommitRequestDataList& commit);

bool KeepSyncUpdate(syncer::DataType type, bool encrypted, const sync_pb::SyncEntity& update);

void SetSyncPasswordTagKey(const std::optional<SyncSecret>& secret);

std::string SyncPasswordTag(const std::string& tag);

}

#endif
