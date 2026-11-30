#ifndef BROWSER_CORE_CLOSED_PAGES_H_
#define BROWSER_CORE_CLOSED_PAGES_H_

#include <set>

#include "base/memory/raw_ptr.h"
#include "base/scoped_observation.h"
#include "components/sessions/core/tab_restore_service.h"
#include "components/sessions/core/tab_restore_service_observer.h"

namespace browser_core {

class ClosedPages : public sessions::TabRestoreServiceObserver {
 public:
  explicit ClosedPages(sessions::TabRestoreService* service);
  ClosedPages(const ClosedPages&) = delete;
  ClosedPages& operator=(const ClosedPages&) = delete;
  ~ClosedPages() override;

  void Forget(const std::set<int>& navigations);

  void TabRestoreServiceChanged(sessions::TabRestoreService* service) override;
  void TabRestoreServiceDestroyed(sessions::TabRestoreService* service) override;

 private:
  bool Forgets(const sessions::SerializedNavigationEntry& navigation) const;
  void TakeOut();

  raw_ptr<sessions::TabRestoreService> service_;
  std::set<int> navigations_;
  bool taking_out_ = false;
  base::ScopedObservation<sessions::TabRestoreService, sessions::TabRestoreServiceObserver>
      observation_{this};
};

}

#endif
