#ifndef BROWSER_CORE_SYNC_WORDS_H_
#define BROWSER_CORE_SYNC_WORDS_H_

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>

namespace browser_core {

using SyncSecret = std::array<uint8_t, 32>;

extern const char* const kSyncWords[2048];

std::string SyncWordsOf(const SyncSecret& secret);

std::optional<SyncSecret> SyncSecretOf(std::string_view words);

}

#endif
