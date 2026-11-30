#include "browser_core/ad_block_carry.h"

#include <memory>

#include "base/files/file_util.h"
#include "base/json/json_reader.h"
#include "base/values.h"
#include "third_party/leveldatabase/env_chromium.h"
#include "third_party/leveldatabase/src/include/leveldb/db.h"

namespace browser_core::ad_block_carry {

namespace {

constexpr char kKey[] = "user-filters";

}

std::optional<std::string> OldFilters(const base::FilePath& folder) {
  if (!base::DirectoryExists(folder)) {
    return std::string();
  }
  leveldb_env::Options options;
  options.create_if_missing = false;
  options.paranoid_checks = true;
  std::unique_ptr<leveldb::DB> db;
  if (!leveldb_env::OpenDB(options, folder.AsUTF8Unsafe(), &db).ok()) {
    return std::nullopt;
  }
  std::string json;
  const leveldb::Status read = db->Get(leveldb::ReadOptions(), kKey, &json);
  if (read.IsNotFound()) {
    return std::string();
  }
  std::optional<base::Value> value =
      read.ok() ? base::JSONReader::Read(json, base::JSON_PARSE_RFC) : std::nullopt;
  if (!value || !value->is_string()) {
    return std::nullopt;
  }
  return value->GetString();
}

}
