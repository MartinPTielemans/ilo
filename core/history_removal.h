#ifndef BROWSER_CORE_HISTORY_REMOVAL_H_
#define BROWSER_CORE_HISTORY_REMOVAL_H_

#include <string>
#include <utility>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/ref_counted.h"
#include "base/memory/scoped_refptr.h"
#include "base/time/time.h"
#include "components/history/core/browser/history_db_task.h"
#include "components/history/core/browser/history_types.h"
#include "components/history/core/browser/keyword_id.h"
#include "components/history/core/browser/url_row.h"
#include "url/gurl.h"

namespace history {
class HistoryBackend;
class HistoryDatabase;
}

namespace browser_core {

struct RemovedPage {
  RemovedPage();
  RemovedPage(const RemovedPage&);
  RemovedPage(RemovedPage&&);
  RemovedPage& operator=(const RemovedPage&);
  RemovedPage& operator=(RemovedPage&&);
  ~RemovedPage();

  history::URLRow row;
  history::VisitVector visits;
  history::VisitSourceMap sources;
  history::KeywordID keyword{};
  std::u16string term;
};

struct RemovedHistory : base::RefCountedThreadSafe<RemovedHistory> {
  RemovedHistory();

  std::vector<RemovedPage> pages;

 private:
  friend class base::RefCountedThreadSafe<RemovedHistory>;
  ~RemovedHistory();
};

class KeepHistory : public history::HistoryDBTask {
 public:
  KeepHistory(scoped_refptr<RemovedHistory> removed,
              std::vector<GURL> pages,
              std::vector<std::pair<history::KeywordID, std::u16string>> searches,
              base::Time begin,
              base::Time end,
              bool take_out,
              base::OnceClosure done);
  KeepHistory(scoped_refptr<RemovedHistory> removed,
              base::Time begin,
              base::Time end,
              base::OnceClosure done);
  ~KeepHistory() override;

  bool RunOnDBThread(history::HistoryBackend* backend, history::HistoryDatabase* db) override;
  void DoneRunOnMainThread() override;

 private:
  void Read(history::HistoryDatabase* db);

  const scoped_refptr<RemovedHistory> removed_;
  const std::vector<GURL> pages_;
  const std::vector<std::pair<history::KeywordID, std::u16string>> searches_;
  const base::Time begin_;
  const base::Time end_;
  const bool take_out_;
  const bool every_page_ = false;
  base::OnceClosure done_;
};

class PutBackHistory : public history::HistoryDBTask {
 public:
  PutBackHistory(scoped_refptr<RemovedHistory> removed, base::OnceClosure done);
  ~PutBackHistory() override;

  bool RunOnDBThread(history::HistoryBackend* backend, history::HistoryDatabase* db) override;
  void DoneRunOnMainThread() override;

 private:
  const scoped_refptr<RemovedHistory> removed_;
  base::OnceClosure done_;
};

}

#endif
