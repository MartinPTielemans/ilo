#ifndef BROWSER_CORE_CLEAR_BOTH_ENGINES_H_
#define BROWSER_CORE_CLEAR_BOTH_ENGINES_H_

#include <cstdint>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/time/time.h"
#include "content/public/browser/browsing_data_remover_delegate.h"

namespace browser_core {

class ClearBothEngines : public content::BrowsingDataRemoverDelegate {
 public:
  using ClearStore =
      base::RepeatingCallback<void(base::Time begin, bool everything, base::OnceClosure done)>;

  ClearBothEngines(content::BrowsingDataRemoverDelegate* chrome,
                   ClearStore clear_store,
                   base::RepeatingClosure clear_choices);
  ClearBothEngines(const ClearBothEngines&) = delete;
  ClearBothEngines& operator=(const ClearBothEngines&) = delete;
  ~ClearBothEngines() override;

  content::BrowsingDataRemoverDelegate* chrome() const { return chrome_; }

  EmbedderOriginTypeMatcher GetOriginTypeMatcher() override;
  bool MayRemoveDownloadHistory() override;
  void RemoveEmbedderData(const base::Time& delete_begin,
                          const base::Time& delete_end,
                          uint64_t remove_mask,
                          content::BrowsingDataFilterBuilder* filter_builder,
                          uint64_t origin_type_mask,
                          base::OnceCallback<void(uint64_t)> callback) override;
  void OnStartRemoving() override;
  void OnDoneRemoving() override;

 private:
  const raw_ptr<content::BrowsingDataRemoverDelegate> chrome_;
  const ClearStore clear_store_;
  const base::RepeatingClosure clear_choices_;
};

}

#endif
