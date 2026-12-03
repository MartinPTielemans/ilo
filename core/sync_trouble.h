#ifndef BROWSER_CORE_SYNC_TROUBLE_H_
#define BROWSER_CORE_SYNC_TROUBLE_H_

#include <string_view>

#include "base/time/time.h"
#include "base/values.h"
#include "browser_core/public/browser_core.h"
#include "components/sync/base/data_type.h"
#include "components/sync/engine/syncer_error.h"

namespace browser_core::sync_trouble {

int KindOfField(std::string_view field);

syncer::DataTypeSet Answered(const base::DictValue& response);

class Refused {
 public:
  void Add(int kind);
  int count() const { return count_; }
  int kind() const { return kind_; }

 private:
  int count_ = 0;
  int kind_ = BC_SYNC_KIND_OTHER;
};

int Classify(const syncer::SyncerError& download,
             const syncer::SyncerError& commit,
             const Refused& refused);

int FailedRefresh(int status);

class Cycles {
 public:
  bool Ended(int trouble, const Refused& refused, base::Time started, base::Time ended);
  void Reset();
  void Read(bc_sync_activity* activity) const;

 private:
  int failed_ = 0;
  base::Time first_;
  base::Time last_;
  int shown_ = BC_SYNC_TROUBLE_NONE;
  base::Time since_;
  Refused refused_;
};

}

#endif
