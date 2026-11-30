#include "browser_core/closed_pages.h"

#include <algorithm>
#include <memory>
#include <vector>

#include "base/auto_reset.h"
#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "components/sessions/core/tab_restore_types.h"

namespace browser_core {

namespace {

bool Holds(const sessions::tab_restore::Tab& tab, const std::set<int>& navigations) {
  return std::ranges::any_of(tab.navigations,
                             [&navigations](const sessions::SerializedNavigationEntry& navigation) {
                               return navigations.contains(navigation.unique_id());
                             });
}

bool Holds(const std::vector<std::unique_ptr<sessions::tab_restore::Tab>>& tabs,
           const std::set<int>& navigations) {
  return std::ranges::any_of(tabs,
                             [&navigations](const auto& tab) { return Holds(*tab, navigations); });
}

bool Holds(const sessions::tab_restore::Entry& entry, const std::set<int>& navigations) {
  using sessions::tab_restore::Type;
  switch (entry.type) {
    case Type::TAB:
      return Holds(static_cast<const sessions::tab_restore::Tab&>(entry), navigations);
    case Type::WINDOW:
      return Holds(static_cast<const sessions::tab_restore::Window&>(entry).tabs, navigations);
    case Type::GROUP:
      return Holds(static_cast<const sessions::tab_restore::Group&>(entry).tabs, navigations);
    case Type::SPLIT:
      return Holds(static_cast<const sessions::tab_restore::Split&>(entry).tabs, navigations);
  }
  return false;
}

}

ClosedPages::ClosedPages(sessions::TabRestoreService* service) : service_(service) {
  if (service_) {
    observation_.Observe(service_);
  }
}

ClosedPages::~ClosedPages() = default;

void ClosedPages::Forget(const std::set<int>& navigations) {
  for (int navigation : navigations) {
    if (navigation != 0) {
      navigations_.insert(navigation);
    }
  }
  TakeOut();
}

void ClosedPages::TabRestoreServiceChanged(sessions::TabRestoreService* service) {
  TakeOut();
}

void ClosedPages::TabRestoreServiceDestroyed(sessions::TabRestoreService* service) {
  observation_.Reset();
  service_ = nullptr;
}

bool ClosedPages::Forgets(const sessions::SerializedNavigationEntry& navigation) const {
  return navigations_.contains(navigation.unique_id());
}

void ClosedPages::TakeOut() {
  if (!service_ || taking_out_ || navigations_.empty()) {
    return;
  }
  if (std::ranges::none_of(service_->entries(),
                           [this](const auto& entry) { return Holds(*entry, navigations_); })) {
    return;
  }
  base::AutoReset<bool> taking_out(&taking_out_, true);
  service_->DeleteNavigationEntries(
      base::BindRepeating(&ClosedPages::Forgets, base::Unretained(this)));
}

}
